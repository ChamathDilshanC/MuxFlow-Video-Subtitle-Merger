mod ai;
mod models;
mod subtitle;

use models::{EngineStatus, ImportedFile, MergeJob, MergeOptions, Pair, QueueSnapshot, Settings};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct AppState {
    inner: Arc<Mutex<InnerState>>,
}

struct InnerState {
    videos: Vec<ImportedFile>,
    subtitles: Vec<ImportedFile>,
    queue: QueueSnapshot,
    cancel_flags: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
    ai_jobs: HashMap<String, models::AiJobSnapshot>,
    ai_cancel_flags: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
    active_pid: Option<u32>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerState {
                videos: Vec::new(),
                subtitles: Vec::new(),
                queue: QueueSnapshot {
                    jobs: Vec::new(),
                    stop_after_current: false,
                    canceled: false,
                },
                cancel_flags: HashMap::new(),
                ai_jobs: HashMap::new(),
                ai_cancel_flags: HashMap::new(),
                active_pid: None,
            })),
        }
    }
}

fn normalized_identity(path: &str) -> String {
    path.trim_end_matches('\\')
        .trim_end_matches('/')
        .replace('/', "\\")
        .to_lowercase()
}

fn series_identity(name: &str) -> Option<String> {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(name);
    let mut value = stem.to_lowercase();
    value = Regex::new(r"\[[^\]]*\]|\([^)]*\)")
        .unwrap()
        .replace_all(&value, " ")
        .into_owned();
    value = Regex::new(
        r"(?i)\b(?:season[\s._-]*[0-9]{1,2}[\s._-]*(?:episode|ep)[\s._-]*[0-9]{1,4}|s[0-9]{1,2}[\s._-]*e[0-9]{1,4}|[0-9]{1,2}x[0-9]{1,4}|(?:episode|ep)[\s._-]*[0-9]{1,4})\b",
    )
    .unwrap()
    .replace_all(&value, " ")
    .into_owned();

    let release_tags = [
        "480p", "720p", "1080p", "2160p", "4k", "8k", "x264", "x265", "h264", "h265", "hevc",
        "web", "webdl", "dl", "webrip", "bluray", "bdrip", "hdrip", "nf", "mflix", "proper",
        "repack",
    ];
    let tokens = Regex::new(r"[a-z0-9]+").unwrap();
    let identity = tokens
        .find_iter(&value)
        .map(|token| token.as_str())
        .filter(|token| !release_tags.contains(token))
        .collect::<String>();
    (!identity.is_empty()).then_some(identity)
}

fn episode_parse(name: &str) -> (Option<i32>, Option<i32>, Option<String>) {
    let lower = name.to_lowercase();
    let patterns = [
        r"(?i)(?:season[\s._-]*([0-9]{1,2})[\s._-]*(?:episode|ep)[\s._-]*([0-9]{1,4}))",
        r"(?i)s([0-9]{1,2})[\s._-]*e([0-9]{1,4})",
        r"(?i)([0-9]{1,2})x([0-9]{1,4})",
        r"(?i)(?:episode|ep)[\s._-]*([0-9]{1,4})",
    ];
    let mut season = None;
    let mut episode = None;
    for (index, pattern) in patterns.iter().enumerate() {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(caps) = re.captures(&lower) {
                if index == 3 {
                    episode = caps.get(1).and_then(|m| m.as_str().parse().ok());
                } else {
                    season = caps.get(1).and_then(|m| m.as_str().parse().ok());
                    episode = caps.get(2).and_then(|m| m.as_str().parse().ok());
                }
                break;
            }
        }
    }

    let series_key = series_identity(name);
    (season, episode, series_key)
}

fn series_matches(video: &Option<String>, subtitle: &Option<String>) -> bool {
    match (video, subtitle) {
        (Some(video), Some(subtitle)) => {
            video == subtitle
                || (video.len().min(subtitle.len()) >= 5
                    && (video.contains(subtitle) || subtitle.contains(video)))
        }
        _ => true,
    }
}

fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn file_extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_lowercase()
}

fn imported_file(path: &str, kind: &str, import_index: usize) -> Result<ImportedFile, String> {
    let source = PathBuf::from(path);
    if !source.is_file() {
        return Err(format!("File does not exist: {}", path));
    }
    let extension = file_extension(&source);
    let allowed = if kind == "video" {
        matches!(
            extension.as_str(),
            "mkv" | "mp4" | "avi" | "mov" | "m4v" | "webm"
        )
    } else {
        matches!(extension.as_str(), "srt" | "vtt" | "ass" | "ssa")
    };
    if !allowed {
        return Err(format!("Unsupported {} extension: .{}", kind, extension));
    }
    let display_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unnamed")
        .to_string();
    let metadata = fs::metadata(&source).map_err(|error| error.to_string())?;
    let (season, episode, series_key) = episode_parse(&display_name);
    Ok(ImportedFile {
        id: Uuid::new_v4().to_string(),
        path: source.to_string_lossy().to_string(),
        display_name,
        kind: kind.to_string(),
        size_bytes: metadata.len(),
        season,
        episode,
        series_key,
        media_format: extension,
        import_index,
    })
}

#[tauri::command]
fn import_files(
    paths: Vec<String>,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Vec<ImportedFile>, String> {
    let mut inner = state.inner.lock().map_err(|_| "State lock failed")?;
    let mut imported = Vec::new();
    let existing: Vec<String> = match kind.as_str() {
        "video" => inner
            .videos
            .iter()
            .map(|file| normalized_identity(&file.path))
            .collect(),
        _ => inner
            .subtitles
            .iter()
            .map(|file| normalized_identity(&file.path))
            .collect(),
    };
    for (index, path) in paths.iter().enumerate() {
        let identity = normalized_identity(path);
        if existing.contains(&identity) {
            continue;
        }
        match imported_file(path, &kind, index) {
            Ok(file) => {
                imported.push(file.clone());
                if kind == "video" {
                    inner.videos.push(file);
                } else {
                    inner.subtitles.push(file);
                }
            }
            Err(error) => eprintln!("{error}"),
        }
    }
    Ok(imported)
}

#[tauri::command]
fn import_folder(
    path: String,
    recursive: bool,
    state: State<'_, AppState>,
) -> Result<Vec<ImportedFile>, String> {
    let root = PathBuf::from(path);
    if !root.is_dir() {
        return Err("Selected path is not a folder".to_string());
    }
    let mut paths = Vec::new();
    fn scan(folder: &Path, recursive: bool, paths: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let ext = file_extension(&path);
                if matches!(
                    ext.as_str(),
                    "mkv" | "mp4" | "avi" | "mov" | "m4v" | "webm" | "srt" | "vtt" | "ass" | "ssa"
                ) {
                    paths.push(path.to_string_lossy().to_string());
                }
            } else if recursive && path.is_dir() {
                scan(&path, true, paths);
            }
        }
    }
    scan(&root, recursive, &mut paths);
    let mut all = Vec::new();
    for path in paths {
        let ext = file_extension(Path::new(&path));
        let kind = if matches!(ext.as_str(), "mkv" | "mp4" | "avi" | "mov" | "m4v" | "webm") {
            "video"
        } else {
            "subtitle"
        };
        let mut inner = state.inner.lock().map_err(|_| "State lock failed")?;
        let identities: Vec<String> = match kind {
            "video" => inner
                .videos
                .iter()
                .map(|file| normalized_identity(&file.path))
                .collect(),
            _ => inner
                .subtitles
                .iter()
                .map(|file| normalized_identity(&file.path))
                .collect(),
        };
        if identities.contains(&normalized_identity(&path)) {
            continue;
        }
        if let Ok(file) = imported_file(&path, kind, inner.videos.len() + inner.subtitles.len()) {
            if kind == "video" {
                inner.videos.push(file.clone());
            } else {
                inner.subtitles.push(file.clone());
            }
            all.push(file);
        }
    }
    Ok(all)
}

#[tauri::command]
fn auto_pair(videos: Vec<ImportedFile>, subtitles: Vec<ImportedFile>) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for video in &videos {
        let has_other_season_video = videos.iter().any(|other| {
            other.id != video.id
                && other.episode == video.episode
                && matches!(
                    (video.season, other.season),
                    (Some(video_season), Some(other_season)) if video_season != other_season
                )
        });
        let candidates: Vec<&ImportedFile> = subtitles
            .iter()
            .filter(|subtitle| {
                subtitle.episode == video.episode
                    && (subtitle.season == video.season
                        || (subtitle.season.is_none()
                            && video.season.is_some()
                            && !has_other_season_video))
            })
            .collect();
        if let (Some(season), Some(episode)) = (video.season, video.episode) {
            if candidates.len() == 1 {
                let candidate = candidates[0];
                let same_series = series_matches(&video.series_key, &candidate.series_key);
                pairs.push(Pair {
                    video_id: video.id.clone(),
                    subtitle_ids: if same_series {
                        vec![candidate.id.clone()]
                    } else {
                        Vec::new()
                    },
                    status: if same_series {
                        "matched".to_string()
                    } else {
                        "needs_review".to_string()
                    },
                    match_method: if same_series {
                        "episode_exact".to_string()
                    } else {
                        "episode_weak".to_string()
                    },
                    reason: Some(if same_series {
                        format!("Exact season S{season:02} episode E{episode:02} match")
                    } else {
                        "Season and episode match, but series names differ".to_string()
                    }),
                    manually_approved: false,
                });
            } else if candidates.len() > 1 {
                pairs.push(Pair {
                    video_id: video.id.clone(),
                    subtitle_ids: Vec::new(),
                    status: "conflict".to_string(),
                    match_method: "episode_weak".to_string(),
                    reason: Some(format!(
                        "Multiple subtitles match S{season:02}E{episode:02}"
                    )),
                    manually_approved: false,
                });
            } else {
                pairs.push(Pair {
                    video_id: video.id.clone(),
                    subtitle_ids: Vec::new(),
                    status: "unmatched".to_string(),
                    match_method: "episode_weak".to_string(),
                    reason: Some(format!("No subtitle found for S{season:02}E{episode:02}")),
                    manually_approved: false,
                });
            }
        } else {
            pairs.push(Pair {
                video_id: video.id.clone(),
                subtitle_ids: Vec::new(),
                status: "needs_review".to_string(),
                match_method: "similarity".to_string(),
                reason: Some("Episode number could not be parsed safely".to_string()),
                manually_approved: false,
            });
        }
    }
    pairs
}

fn find_engine(app: &AppHandle) -> EngineStatus {
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("mkvtoolnix").join("mkvmerge.exe"));
    }
    candidates.push(PathBuf::from(r"C:\Program Files\MKVToolNix\mkvmerge.exe"));
    candidates.push(PathBuf::from(
        r"C:\Program Files (x86)\MKVToolNix\mkvmerge.exe",
    ));
    for candidate in candidates {
        if candidate.is_file() {
            if let Ok(output) = hidden_command(&candidate).arg("--version").output() {
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if output.status.success() {
                    return EngineStatus {
                        available: true,
                        path: Some(candidate.to_string_lossy().to_string()),
                        version: Some(version),
                        message: "MKVToolNix engine is ready".to_string(),
                    };
                }
            }
        }
    }
    EngineStatus {
        available: false,
        path: None,
        version: None,
        message: "MKVToolNix was not found. Install MKVToolNix or rebuild with the bundled engine."
            .to_string(),
    }
}

#[tauri::command]
fn get_engine_status(app: AppHandle) -> EngineStatus {
    find_engine(&app)
}

fn emit_queue(app: &AppHandle, queue: &QueueSnapshot) {
    let _ = app.emit("muxflow://queue-state", queue);
}

fn read_engine_output<R: Read>(
    stream: R,
    progress_regex: Regex,
    inner_arc: Arc<Mutex<InnerState>>,
    app: AppHandle,
    job_id: String,
) -> Vec<String> {
    let mut diagnostics = Vec::new();
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if let Some(caps) = progress_regex.captures(&line) {
            if let Ok(percent) = caps[1].parse::<u8>() {
                update_job(
                    &inner_arc,
                    &app,
                    &job_id,
                    "running",
                    Some(percent.min(100)),
                    "Muxing tracks",
                    None,
                    None,
                );
            }
        } else if !line.trim().is_empty() {
            if diagnostics.len() == 5 {
                diagnostics.remove(0);
            }
            diagnostics.push(line.chars().take(240).collect::<String>());
        }
    }
    diagnostics
}

#[tauri::command]
fn start_merge(
    app: AppHandle,
    pairs: Vec<Pair>,
    options: MergeOptions,
    preserve_completed: bool,
    state: State<'_, AppState>,
) -> Result<QueueSnapshot, String> {
    if options.output_directory.is_empty() {
        return Err("Choose an output folder".to_string());
    }
    fs::create_dir_all(&options.output_directory)
        .map_err(|error| format!("Cannot create output folder: {error}"))?;
    let engine = find_engine(&app);
    if !engine.available {
        return Err(engine.message);
    }
    let engine_path = PathBuf::from(engine.path.ok_or("Engine path unavailable")?);

    let mut inner = state.inner.lock().map_err(|_| "State lock failed")?;
    let (completed_jobs, previous_errors) =
        merge_retry_context(&inner.queue.jobs, preserve_completed);
    let files: HashMap<String, ImportedFile> = inner
        .videos
        .iter()
        .map(|file| (file.id.clone(), file.clone()))
        .collect();
    let subtitles: HashMap<String, ImportedFile> = inner
        .subtitles
        .iter()
        .map(|file| (file.id.clone(), file.clone()))
        .collect();
    let mut jobs = Vec::new();
    inner.queue.jobs = completed_jobs;
    inner.queue.stop_after_current = false;
    inner.queue.canceled = false;
    inner.active_pid = None;
    inner.cancel_flags.clear();

    for pair in &pairs {
        let job_id = Uuid::new_v4().to_string();
        inner.cancel_flags.insert(
            job_id.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        jobs.push(MergeJob {
            id: job_id,
            video_id: pair.video_id.clone(),
            status: "queued".to_string(),
            percent: None,
            message: Some("Waiting".to_string()),
            output_path: None,
            error_code: None,
            last_error: previous_errors.get(&pair.video_id).cloned(),
        });
    }
    inner.queue.jobs.extend(jobs.clone());
    let snapshot = inner.queue.clone();
    emit_queue(&app, &snapshot);

    let inner_arc = state.inner.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let progress_regex = Regex::new(r"#GUI#progress ([0-9]+)").unwrap();
        for job in jobs {
            let should_stop = {
                let inner = inner_arc.lock().unwrap();
                inner.queue.stop_after_current
            };
            if should_stop {
                break;
            }
            let pair = pairs
                .iter()
                .find(|candidate| candidate.video_id == job.video_id);
            let video = files.get(&job.video_id);
            let subtitle = pair
                .and_then(|p| p.subtitle_ids.first())
                .and_then(|id| subtitles.get(id));
            if pair.is_none() || video.is_none() || subtitle.is_none() {
                update_job(
                    &inner_arc,
                    &app,
                    &job.id,
                    "failed",
                    None,
                    "Pair data unavailable",
                    None,
                    Some("INVALID_PAIR"),
                );
                continue;
            }
            let video = video.unwrap();
            let subtitle = subtitle.unwrap();
            update_job(
                &inner_arc,
                &app,
                &job.id,
                "running",
                Some(0),
                "Starting mkvmerge",
                None,
                None,
            );
            let mut stem = Path::new(&video.path)
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("output")
                .to_string();
            if options.naming_pattern == "clean" {
                stem = stem
                    .split(['[', '('])
                    .next()
                    .unwrap_or(&stem)
                    .trim()
                    .to_string();
            }
            let output_dir = PathBuf::from(&options.output_directory);
            let final_path = unique_output_path(&output_dir, &stem, &options.collision_policy);
            let temp_path = output_dir.join(format!("{}.{}.partial.mkv", stem, &job.id[..8]));

            let mut args = vec![
                "--gui-mode".to_string(),
                "-o".to_string(),
                temp_path.to_string_lossy().to_string(),
            ];
            if !options.preserve_original_subtitle_tracks {
                args.push("--no-subtitles".to_string());
            }
            args.push(video.path.clone());
            args.push("--language".to_string());
            args.push(format!("0:{}", options.language_code));
            args.push("--track-name".to_string());
            args.push(format!("0:{}", options.language_code));
            if options.mark_subtitle_default {
                args.push("--default-track-flag".to_string());
                args.push("0:yes".to_string());
            }
            args.push(subtitle.path.clone());

            let mut child = match hidden_command(&engine_path)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(error) => {
                    update_job(
                        &inner_arc,
                        &app,
                        &job.id,
                        "failed",
                        None,
                        &format!("Engine failed to start: {error}"),
                        None,
                        Some("ENGINE_START"),
                    );
                    continue;
                }
            };
            {
                let mut inner = inner_arc.lock().unwrap();
                inner.active_pid = child.id().into();
            }
            let stdout_reader = child.stdout.take().map(|stdout| {
                let progress_regex = progress_regex.clone();
                let inner_arc = inner_arc.clone();
                let app = app.clone();
                let job_id = job.id.clone();
                std::thread::spawn(move || {
                    read_engine_output(stdout, progress_regex, inner_arc, app, job_id)
                })
            });
            let mut diagnostics = Vec::new();
            if let Some(stderr) = child.stderr.take() {
                diagnostics = read_engine_output(
                    stderr,
                    progress_regex.clone(),
                    inner_arc.clone(),
                    app.clone(),
                    job.id.clone(),
                );
            }
            if let Some(reader) = stdout_reader {
                if let Ok(lines) = reader.join() {
                    diagnostics.extend(lines);
                }
            }
            let status = child.wait();

            let canceled = {
                let inner = inner_arc.lock().unwrap();
                inner
                    .cancel_flags
                    .get(&job.id)
                    .map(|flag| flag.load(std::sync::atomic::Ordering::SeqCst))
                    .unwrap_or(false)
            };
            {
                let mut inner = inner_arc.lock().unwrap();
                inner.active_pid = None;
            }
            if canceled {
                let _ = fs::remove_file(&temp_path);
                update_job(
                    &inner_arc,
                    &app,
                    &job.id,
                    "canceled",
                    None,
                    "Canceled by user",
                    None,
                    Some("CANCELED"),
                );
                continue;
            }
            match status {
                Ok(exit) if matches!(exit.code(), Some(0 | 1)) && temp_path.is_file() => {
                    if verify_output(&engine_path, &temp_path) {
                        match fs::rename(&temp_path, &final_path) {
                            Ok(_) => update_job(
                                &inner_arc,
                                &app,
                                &job.id,
                                "completed",
                                Some(100),
                                if exit.code() == Some(1) {
                                    "Completed with MKVToolNix warnings"
                                } else {
                                    "Verified and completed"
                                },
                                Some(final_path.to_string_lossy().to_string()),
                                None,
                            ),
                            Err(error) => {
                                let _ = fs::remove_file(&temp_path);
                                update_job(
                                    &inner_arc,
                                    &app,
                                    &job.id,
                                    "failed",
                                    None,
                                    &format!("Could not finalize output: {error}"),
                                    None,
                                    Some("OUTPUT_PUBLISH"),
                                );
                            }
                        }
                    } else {
                        let _ = fs::remove_file(&temp_path);
                        update_job(
                            &inner_arc,
                            &app,
                            &job.id,
                            "failed",
                            None,
                            "Output verification failed",
                            None,
                            Some("VERIFY_FAILED"),
                        );
                    }
                }
                Ok(_) => {
                    let _ = fs::remove_file(&temp_path);
                    let message = if diagnostics.is_empty() {
                        "MKVToolNix returned an unsuccessful exit".to_string()
                    } else {
                        format!("MKVToolNix failed: {}", diagnostics.join(" | "))
                    };
                    update_job(
                        &inner_arc,
                        &app,
                        &job.id,
                        "failed",
                        None,
                        &message,
                        None,
                        Some("ENGINE_FAILED"),
                    );
                }
                Err(error) => update_job(
                    &inner_arc,
                    &app,
                    &job.id,
                    "failed",
                    None,
                    &format!("Could not wait for engine: {error}"),
                    None,
                    Some("PROCESS_ERROR"),
                ),
            }
        }
    });
    Ok(snapshot)
}

fn unique_output_path(output_dir: &Path, stem: &str, policy: &str) -> PathBuf {
    let initial = output_dir.join(format!("{stem}.mkv"));
    if !initial.exists() || policy == "rename" {
        let mut candidate = initial.clone();
        let mut index = 2;
        while candidate.exists() {
            candidate = output_dir.join(format!("{stem} ({index}).mkv"));
            index += 1;
        }
        candidate
    } else {
        initial
    }
}

fn verify_output(engine: &Path, output: &Path) -> bool {
    let Ok(metadata) = fs::metadata(output) else {
        return false;
    };
    if metadata.len() == 0 {
        return false;
    }
    let Ok(output_json) = hidden_command(engine)
        .args(["-J", &output.to_string_lossy()])
        .output()
    else {
        return false;
    };
    if !output_json.status.success() {
        return false;
    }
    let Ok(json) = serde_json::from_slice::<Value>(&output_json.stdout) else {
        return false;
    };
    let tracks = json.get("tracks").and_then(Value::as_array);
    tracks
        .map(|tracks| {
            tracks
                .iter()
                .any(|track| track.get("type").and_then(Value::as_str) == Some("video"))
        })
        .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn update_job(
    inner_arc: &Arc<Mutex<InnerState>>,
    app: &AppHandle,
    job_id: &str,
    status: &str,
    percent: Option<u8>,
    message: &str,
    output: Option<String>,
    error: Option<&str>,
) {
    let snapshot = {
        let mut inner = inner_arc.lock().unwrap();
        if let Some(job) = inner.queue.jobs.iter_mut().find(|job| job.id == job_id) {
            job.status = status.to_string();
            job.percent = percent;
            job.message = Some(message.to_string());
            job.output_path = output;
            job.error_code = error.map(str::to_string);
            if status == "failed" {
                job.last_error = Some(message.to_string());
            } else if status == "completed" {
                job.last_error = None;
            }
        }
        inner.queue.clone()
    };
    emit_queue(app, &snapshot);
}

#[tauri::command]
fn cancel_job(job_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let mut inner = state.inner.lock().map_err(|_| "State lock failed")?;
    if let Some(flag) = inner.cancel_flags.get(&job_id) {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    if let Some(pid) = inner.active_pid {
        let _ = hidden_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output();
    }
    inner.queue.canceled = true;
    Ok(())
}

#[tauri::command]
fn stop_after_current(state: State<'_, AppState>) -> Result<(), String> {
    let mut inner = state.inner.lock().map_err(|_| "State lock failed")?;
    inner.queue.stop_after_current = true;
    Ok(())
}

#[tauri::command]
fn merge_retry_context(
    existing_jobs: &[MergeJob],
    preserve_completed: bool,
) -> (Vec<MergeJob>, HashMap<String, String>) {
    if !preserve_completed {
        return (Vec::new(), HashMap::new());
    }

    let completed_jobs = existing_jobs
        .iter()
        .filter(|job| job.status == "completed")
        .cloned()
        .collect();
    let previous_errors = existing_jobs
        .iter()
        .filter(|job| job.status == "failed")
        .filter_map(|job| {
            job.last_error
                .clone()
                .or_else(|| job.message.clone())
                .map(|message| (job.video_id.clone(), message))
        })
        .collect();
    (completed_jobs, previous_errors)
}

#[tauri::command]
fn get_queue_snapshot(state: State<'_, AppState>) -> QueueSnapshot {
    state
        .inner
        .lock()
        .map(|inner| inner.queue.clone())
        .unwrap_or(QueueSnapshot {
            jobs: Vec::new(),
            stop_after_current: false,
            canceled: false,
        })
}

fn default_settings() -> Settings {
    Settings {
        output_directory: String::new(),
        language_code: "sin".to_string(),
        mark_subtitle_default: true,
        preserve_original_subtitle_tracks: false,
        collision_policy: "rename".to_string(),
        naming_pattern: "clean".to_string(),
    }
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<Settings, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file = dir.join("settings.json");
    if file.is_file() {
        let bytes = fs::read(&file).map_err(|error| error.to_string())?;
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())
    } else {
        Ok(default_settings())
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file = dir.join("settings.json");
    let temp = dir.join("settings.json.tmp");
    let json = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    fs::write(&temp, json).map_err(|error| error.to_string())?;
    fs::rename(temp, file).map_err(|error| error.to_string())
}

#[tauri::command]
fn open_output_folder(_app: AppHandle, path: String) -> Result<(), String> {
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            import_files,
            import_folder,
            auto_pair,
            get_engine_status,
            start_merge,
            cancel_job,
            stop_after_current,
            get_queue_snapshot,
            get_settings,
            save_settings,
            open_output_folder,
            ai::get_ai_capabilities_command,
            ai::probe_media,
            ai::start_ai_batch,
            ai::cancel_ai_job,
            ai::get_ai_job,
            ai::export_subtitle,
            ai::import_ai_model,
            ai::download_ai_model
        ])
        .run(tauri::generate_context!())
        .expect("error while running MuxFlow");
}

#[cfg(test)]
mod tests {
    use super::{auto_pair, episode_parse, merge_retry_context};
    use crate::models::{ImportedFile, MergeJob};

    fn merge_job(video_id: &str, status: &str, message: &str) -> MergeJob {
        MergeJob {
            id: format!("job-{video_id}"),
            video_id: video_id.to_string(),
            status: status.to_string(),
            percent: None,
            message: Some(message.to_string()),
            output_path: None,
            error_code: None,
            last_error: (status == "failed").then(|| message.to_string()),
        }
    }

    fn imported_file(id: &str, name: &str, kind: &str) -> ImportedFile {
        let (season, episode, series_key) = episode_parse(name);
        ImportedFile {
            id: id.to_string(),
            path: name.to_string(),
            display_name: name.to_string(),
            kind: kind.to_string(),
            size_bytes: 0,
            season,
            episode,
            series_key,
            media_format: String::new(),
            import_index: 0,
        }
    }

    #[test]
    fn parses_s01e09() {
        let (season, episode, _series) = episode_parse("Backstreet.Rookie.S01E09.1080p.WEB-DL.mkv");
        assert_eq!(season, Some(1));
        assert_eq!(episode, Some(9));
    }

    #[test]
    fn parses_one_x_eleven() {
        let (season, episode, _series) = episode_parse("Backstreet.Rookie.1x11.si.srt");
        assert_eq!(season, Some(1));
        assert_eq!(episode, Some(11));
    }

    #[test]
    fn parses_season_and_episode_words() {
        let (season, episode, _series) = episode_parse("Backstreet Rookie Season 1 Episode 11.srt");
        assert_eq!(season, Some(1));
        assert_eq!(episode, Some(11));
    }

    #[test]
    fn ignores_quality_numbers_as_episode() {
        let (_season, episode, _series) = episode_parse("Movie.2025.1080p.x265.mkv");
        assert_ne!(episode, Some(1080));
        assert_ne!(episode, Some(2025));
    }

    #[test]
    fn auto_pairs_release_filename_with_seasonless_episode_subtitle() {
        let video = imported_file(
            "video-1",
            "MFlix_The.Frog.S01E01.NF.x264.720p[MFlix.Org].mkv",
            "video",
        );
        let subtitle = imported_file("subtitle-1", "THEFROG EP01.vtt", "subtitle");

        let pairs = auto_pair(vec![video], vec![subtitle]);

        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "matched");
        assert_eq!(pairs[0].subtitle_ids, vec!["subtitle-1"]);
    }

    #[test]
    fn does_not_reuse_seasonless_subtitle_across_multiple_seasons() {
        let season_one = imported_file("video-1", "The.Frog.S01E01.mkv", "video");
        let season_two = imported_file("video-2", "The.Frog.S02E01.mkv", "video");
        let subtitle = imported_file("subtitle-1", "The.Frog.EP01.vtt", "subtitle");

        let pairs = auto_pair(vec![season_one, season_two], vec![subtitle]);

        assert!(pairs.iter().all(|pair| pair.status == "unmatched"));
    }

    #[test]
    fn retry_context_keeps_completed_jobs_and_previous_failure_details() {
        let jobs = vec![
            merge_job("video-completed", "completed", "Done"),
            merge_job("video-failed", "failed", "mkvmerge rejected the input"),
        ];

        let (completed, previous_errors) = merge_retry_context(&jobs, true);

        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].video_id, "video-completed");
        assert_eq!(
            previous_errors.get("video-failed").map(String::as_str),
            Some("mkvmerge rejected the input")
        );
    }

    #[test]
    fn fresh_merge_does_not_preserve_old_jobs_or_errors() {
        let jobs = vec![merge_job("video-failed", "failed", "Previous failure")];

        let (completed, previous_errors) = merge_retry_context(&jobs, false);

        assert!(completed.is_empty());
        assert!(previous_errors.is_empty());
    }
}
