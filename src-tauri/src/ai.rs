//! Offline subtitle generation orchestration.
//!
//! Heavy work stays in Rust and is delegated to explicitly discovered local
//! executables. No network process or shell command is used during generation.

use crate::{
    models::{
        AiCapabilities, AiJobSnapshot, AiModelStatus, AiSubtitleOptions, AudioTrack,
        LanguageOption, MediaProbe, SubtitleSegment, ToolStatus,
    },
    subtitle::{parse_srt, parse_vtt, render_srt, render_vtt, validate_segments},
    AppState, InnerState,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

const LANGUAGE_OPTIONS: &[(&str, &str, &str, &str)] = &[
    ("eng", "English", "en", "eng_Latn"),
    ("kor", "Korean", "ko", "kor_Hang"),
    ("sin", "Sinhala", "si", "sin_Sinh"),
    ("tam", "Tamil", "ta", "tam_Taml"),
    ("hin", "Hindi", "hi", "hin_Deva"),
    ("jpn", "Japanese", "ja", "jpn_Jpan"),
];

const WHISPER_SMALL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin";
const WHISPER_SMALL_SHA256: &str =
    "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b";
const WHISPER_SMALL_SIZE: u64 = 487_601_967;
const WHISPER_BASE_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
const WHISPER_BASE_SHA256: &str =
    "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe";
const WHISPER_BASE_SIZE: u64 = 147_951_465;

#[derive(Debug)]
struct ProcessResult {
    success: bool,
    canceled: bool,
    stdout: String,
    stderr: String,
}

#[derive(Debug, Deserialize)]
struct ProbeResponse {
    #[serde(default)]
    streams: Vec<ProbeStream>,
    format: Option<ProbeFormat>,
}

#[derive(Debug, Deserialize)]
struct ProbeStream {
    index: Option<u32>,
    codec_type: Option<String>,
    codec_name: Option<String>,
    channels: Option<u32>,
    sample_rate: Option<String>,
    tags: Option<ProbeTags>,
}

#[derive(Debug, Deserialize)]
struct ProbeTags {
    language: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

pub fn get_ai_capabilities(app: AppHandle) -> AiCapabilities {
    let ffmpeg = find_tool_status(&app, &["ffmpeg.exe", "ffmpeg"], "FFmpeg");
    let ffprobe = find_tool_status(&app, &["ffprobe.exe", "ffprobe"], "ffprobe");
    let whisper = find_tool_status(
        &app,
        &["whisper-cli.exe", "whisper-cli", "main.exe"],
        "whisper.cpp",
    );
    let translator = find_tool_status(
        &app,
        &[
            "muxflow-translator.exe",
            "muxflow-translator",
            "ct2-translator.exe",
        ],
        "offline translator helper",
    );
    let mkvmerge = super::find_engine(&app);
    let models = discover_models(&app, translator.available);
    AiCapabilities {
        ffmpeg,
        ffprobe,
        whisper,
        translator,
        mkvmerge: ToolStatus {
            available: mkvmerge.available,
            path: mkvmerge.path,
            version: mkvmerge.version,
            message: mkvmerge.message,
        },
        models,
        languages: LANGUAGE_OPTIONS
            .iter()
            .map(|(code, label, whisper_code, nllb_code)| LanguageOption {
                code: (*code).to_string(),
                label: (*label).to_string(),
                whisper_code: (*whisper_code).to_string(),
                nllb_code: (*nllb_code).to_string(),
            })
            .collect(),
        recommended_threads: std::thread::available_parallelism()
            .map(|value| value.get().min(6) as u16)
            .unwrap_or(4),
    }
}

#[tauri::command]
pub fn get_ai_capabilities_command(app: AppHandle) -> AiCapabilities {
    get_ai_capabilities(app)
}

#[tauri::command]
pub fn probe_media(app: AppHandle, path: String) -> Result<MediaProbe, String> {
    probe_media_path(&app, Path::new(&path))
}

#[tauri::command]
pub fn start_ai_batch(
    app: AppHandle,
    video_paths: Vec<String>,
    options: AiSubtitleOptions,
    state: State<'_, AppState>,
) -> Result<Vec<AiJobSnapshot>, String> {
    if video_paths.is_empty() {
        return Err("Add at least one video before generating subtitles".to_string());
    }
    if options.output_directory.trim().is_empty() {
        return Err("Choose an output folder before generating subtitles".to_string());
    }
    if options.target_languages.is_empty() {
        return Err("Choose at least one target subtitle language".to_string());
    }
    for path in &video_paths {
        if !Path::new(path).is_file() {
            return Err(format!("Video does not exist: {path}"));
        }
    }

    fs::create_dir_all(&options.output_directory).map_err(|error| error.to_string())?;
    let inner_arc = state.inner.clone();
    let mut jobs = Vec::new();
    {
        let mut inner = inner_arc.lock().map_err(|_| "State lock failed")?;
        for video_path in video_paths {
            let id = Uuid::new_v4().to_string();
            let snapshot = AiJobSnapshot {
                id: id.clone(),
                video_path,
                status: "queued".to_string(),
                stage: "queued".to_string(),
                percent: None,
                message: "Waiting for the local worker".to_string(),
                source_language: None,
                target_languages: options.target_languages.clone(),
                subtitle_paths: Vec::new(),
                output_paths: Vec::new(),
                segments: None,
                error_code: None,
                last_error: None,
            };
            inner
                .ai_cancel_flags
                .insert(id.clone(), Arc::new(AtomicBool::new(false)));
            inner.ai_jobs.insert(id, snapshot.clone());
            emit_ai_job(&app, &snapshot);
            jobs.push(snapshot);
        }
    }

    let worker_jobs = jobs.clone();
    tauri::async_runtime::spawn_blocking(move || {
        for job in worker_jobs {
            let cancel_flag = inner_arc
                .lock()
                .ok()
                .and_then(|inner| inner.ai_cancel_flags.get(&job.id).cloned())
                .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
            if let Err(error) = run_generation(&app, &inner_arc, &job, &options, cancel_flag) {
                update_ai_job(
                    &inner_arc, &app, &job.id, "failed", "failed", None, &error, None, None,
                );
            }
        }
    });
    Ok(jobs)
}

#[tauri::command]
pub fn cancel_ai_job(job_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let inner = state.inner.lock().map_err(|_| "State lock failed")?;
    if let Some(flag) = inner.ai_cancel_flags.get(&job_id) {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(pid) = inner.active_pid {
        let _ = super::hidden_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output();
    }
    Ok(())
}

#[tauri::command]
pub fn get_ai_job(job_id: String, state: State<'_, AppState>) -> Option<AiJobSnapshot> {
    state
        .inner
        .lock()
        .ok()
        .and_then(|inner| inner.ai_jobs.get(&job_id).cloned())
}

#[tauri::command]
pub fn export_subtitle(
    format: String,
    path: String,
    segments: Vec<SubtitleSegment>,
) -> Result<String, String> {
    let output = match format.to_lowercase().as_str() {
        "srt" => render_srt(&segments)?,
        "vtt" => render_vtt(&segments)?,
        _ => return Err("Subtitle format must be SRT or VTT".to_string()),
    };
    let target = PathBuf::from(path);
    let extension = target
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if extension != format.to_lowercase() {
        return Err("The output extension does not match the selected subtitle format".to_string());
    }
    let parent = target.parent().ok_or("Subtitle output folder is missing")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temp = target.with_extension(format!("{extension}.partial"));
    fs::write(&temp, output.as_bytes()).map_err(|error| error.to_string())?;
    fs::rename(&temp, &target).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub fn import_ai_model(
    app: AppHandle,
    source_path: String,
    kind: String,
) -> Result<String, String> {
    let source = PathBuf::from(source_path);
    if !source.exists() {
        return Err("The selected model path does not exist".to_string());
    }
    if kind != "asr" && kind != "translation" {
        return Err("Model kind must be asr or translation".to_string());
    }
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("models");
    let destination = if kind == "asr" {
        let name = source
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("Invalid model filename")?;
        if !name.ends_with(".bin") {
            return Err("Whisper models must be .bin files".to_string());
        }
        let (expected_size, expected_sha256) = match name {
            "ggml-small.bin" => (WHISPER_SMALL_SIZE, WHISPER_SMALL_SHA256),
            "ggml-base.bin" => (WHISPER_BASE_SIZE, WHISPER_BASE_SHA256),
            _ => return Err(
                "Only the official multilingual Whisper Small or Base model files are supported"
                    .to_string(),
            ),
        };
        let actual_size = fs::metadata(&source)
            .map_err(|error| error.to_string())?
            .len();
        if actual_size != expected_size {
            return Err(format!(
                "Model size mismatch: expected {expected_size} bytes, received {actual_size}"
            ));
        }
        let actual_sha256 = sha256_file(&source)?;
        if actual_sha256 != expected_sha256 {
            return Err(format!(
                "Model checksum mismatch: expected {expected_sha256}, received {actual_sha256}"
            ));
        }
        root.join("whisper").join(name)
    } else {
        if !source.is_dir()
            || !source.join("model.bin").is_file()
            || !source.join("config.json").is_file()
            || !source.join("tokenizer.json").is_file()
            || !source.join("sentencepiece.bpe.model").is_file()
        {
            return Err(
                "The translation model must be a local CTranslate2 NLLB directory containing model.bin, config.json, tokenizer.json, and sentencepiece.bpe.model"
                    .to_string(),
            );
        }
        root.join("translation").join("nllb-200-distilled-600M")
    };
    if source.is_dir() {
        copy_directory(&source, &destination)?;
    } else {
        fs::create_dir_all(destination.parent().ok_or("Invalid model destination")?)
            .map_err(|error| error.to_string())?;
        fs::copy(&source, &destination).map_err(|error| error.to_string())?;
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
pub fn download_ai_model(app: AppHandle, model_id: String) -> Result<String, String> {
    let (url, expected_size, expected_sha256, filename) = match model_id.as_str() {
        "whisper-small" => (
            WHISPER_SMALL_URL,
            WHISPER_SMALL_SIZE,
            WHISPER_SMALL_SHA256,
            "ggml-small.bin",
        ),
        "whisper-base" => (
            WHISPER_BASE_URL,
            WHISPER_BASE_SIZE,
            WHISPER_BASE_SHA256,
            "ggml-base.bin",
        ),
        "nllb-200-distilled-600M" => {
            return Err(
                "NLLB is license-restricted and must be imported from a user-authorized local source; MuxFlow does not download or redistribute it".to_string(),
            )
        }
        _ => return Err(format!("Unknown AI model: {model_id}")),
    };
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("models")
        .join("whisper");
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let destination = root.join(filename);
    let partial = destination.with_extension("bin.partial");
    let client = reqwest::blocking::Client::builder()
        .user_agent("MuxFlow/1.0 offline-model-installer")
        .build()
        .map_err(|error| format!("Could not initialize secure model downloader: {error}"))?;
    let mut response = client
        .get(url)
        .send()
        .map_err(|error| format!("Could not download {model_id}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Model server returned HTTP {}", response.status()));
    }
    if let Some(content_length) = response.content_length() {
        if content_length != expected_size {
            return Err(format!(
                "Model size header mismatch: expected {expected_size} bytes, received {content_length}"
            ));
        }
    }
    let mut file = fs::File::create(&partial).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|error| format!("Model download failed: {error}"))?;
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > expected_size {
            let _ = fs::remove_file(&partial);
            return Err("Downloaded model is larger than the verified manifest".to_string());
        }
        file.write_all(&buffer[..read])
            .map_err(|error| error.to_string())?;
        hasher.update(&buffer[..read]);
    }
    file.flush().map_err(|error| error.to_string())?;
    drop(file);
    let actual_sha256 = format!("{:x}", hasher.finalize());
    if total != expected_size || actual_sha256 != expected_sha256 {
        let _ = fs::remove_file(&partial);
        return Err(format!(
            "Model integrity check failed: expected {expected_sha256} ({expected_size} bytes), received {actual_sha256} ({total} bytes)"
        ));
    }
    if destination.exists() {
        fs::remove_file(&destination)
            .map_err(|error| format!("Could not replace the existing verified model: {error}"))?;
    }
    fs::rename(&partial, &destination).map_err(|error| error.to_string())?;
    Ok(destination.to_string_lossy().to_string())
}

fn run_generation(
    app: &AppHandle,
    inner_arc: &Arc<Mutex<InnerState>>,
    job: &AiJobSnapshot,
    options: &AiSubtitleOptions,
    cancel_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    let capabilities = get_ai_capabilities(app.clone());
    require_available(&capabilities.ffmpeg, "FFmpeg")?;
    require_available(&capabilities.whisper, "whisper.cpp")?;
    let model = capabilities
        .models
        .iter()
        .find(|model| model.id == options.model_id && model.kind == "asr" && model.ready)
        .ok_or_else(|| {
            format!(
                "The selected Whisper model is not installed: {}",
                options.model_id
            )
        })?;
    let model_path = model.path.clone().ok_or("Whisper model path is missing")?;
    let probe = probe_media_path(app, Path::new(&job.video_path))?;
    let requested_track = options.audio_track_index.unwrap_or(0);
    let track = probe
        .audio_tracks
        .iter()
        .find(|track| track.index == requested_track)
        .or_else(|| probe.audio_tracks.first())
        .ok_or("The selected audio track does not exist")?;
    let cache_root = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("ai-jobs")
        .join(&job.id);
    fs::create_dir_all(&cache_root).map_err(|error| error.to_string())?;
    let wav = cache_root.join("audio.wav");
    let transcript_base = cache_root.join("transcript");

    update_ai_job(
        inner_arc,
        app,
        &job.id,
        "running",
        "extracting",
        Some(10),
        "Extracting 16 kHz mono audio",
        None,
        None,
    );
    let ffmpeg_path = capabilities.ffmpeg.path.ok_or("FFmpeg path is missing")?;
    let extraction = run_process(
        inner_arc,
        &ffmpeg_path,
        &[
            "-y",
            "-v",
            "error",
            "-i",
            &job.video_path,
            "-map",
            &format!("0:{}", track.index),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_s16le",
            &wav.to_string_lossy(),
        ],
        cancel_flag.clone(),
    )?;
    ensure_process_succeeded(extraction, "FFmpeg audio extraction")?;

    update_ai_job(
        inner_arc,
        app,
        &job.id,
        "running",
        "transcribing",
        Some(25),
        "Transcribing with local whisper.cpp",
        None,
        None,
    );
    let whisper_path = capabilities
        .whisper
        .path
        .ok_or("whisper.cpp path is missing")?;
    let mut whisper_args = vec![
        "-m".to_string(),
        model_path,
        "-f".to_string(),
        wav.to_string_lossy().to_string(),
        "-oj".to_string(),
        "-osrt".to_string(),
        "-of".to_string(),
        transcript_base.to_string_lossy().to_string(),
        "-t".to_string(),
        options.cpu_threads.clamp(1, 12).to_string(),
        "-np".to_string(),
    ];
    if options.source_language != "auto" {
        whisper_args.extend([
            "-l".to_string(),
            whisper_code(&options.source_language).to_string(),
        ]);
    }
    let whisper_refs = whisper_args.iter().map(String::as_str).collect::<Vec<_>>();
    let transcription = run_process(inner_arc, &whisper_path, &whisper_refs, cancel_flag.clone())?;
    ensure_process_succeeded(transcription, "whisper.cpp transcription")?;
    let srt_path = transcript_base.with_extension("srt");
    let source_text = fs::read_to_string(&srt_path)
        .map_err(|error| format!("whisper.cpp did not produce SRT output: {error}"))?;
    let source_segments = parse_generated_subtitles(&srt_path, &source_text)?;
    let detected = detect_language(&transcript_base.with_extension("json")).unwrap_or_else(|| {
        if options.source_language == "auto" {
            "und".to_string()
        } else {
            options.source_language.clone()
        }
    });
    let source_language = if options.source_language == "auto" {
        language_from_whisper(&detected)
    } else {
        options.source_language.clone()
    };
    update_ai_job(
        inner_arc,
        app,
        &job.id,
        "running",
        "translating",
        Some(50),
        &format!("Transcript ready ({})", source_language),
        Some(source_language.clone()),
        None,
    );

    let mut subtitle_paths = Vec::new();
    let mut output_paths = Vec::new();
    let mut ordered_languages = options.target_languages.clone();
    if options.include_original
        && source_language != "und"
        && !ordered_languages
            .iter()
            .any(|language| language == &source_language)
    {
        ordered_languages.insert(0, source_language.clone());
    }
    for (index, target) in ordered_languages.iter().enumerate() {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err("Canceled by user".to_string());
        }
        let segments = if target == &source_language {
            source_segments.clone()
        } else {
            require_available(&capabilities.translator, "offline translator helper")?;
            let translation_model = capabilities
                .models
                .iter()
                .find(|model| model.kind == "translation" && model.ready)
                .ok_or("No licensed local translation model is installed")?;
            translate_segments(
                inner_arc,
                &capabilities.translator,
                translation_model,
                &source_segments,
                &source_language,
                target,
                &cache_root,
                cancel_flag.clone(),
            )?
        };
        validate_segments(&segments)?;
        let extension = if options.output_format.eq_ignore_ascii_case("vtt") {
            "vtt"
        } else {
            "srt"
        };
        let stem = safe_stem(Path::new(&job.video_path));
        let subtitle_path = unique_path(
            Path::new(&options.output_directory),
            &format!("{stem}.{target}"),
            extension,
        );
        let contents = if extension == "vtt" {
            render_vtt(&segments)?
        } else {
            render_srt(&segments)?
        };
        atomic_write(&subtitle_path, contents.as_bytes())?;
        subtitle_paths.push(subtitle_path.to_string_lossy().to_string());
        update_ai_job(
            inner_arc,
            app,
            &job.id,
            "running",
            "validating",
            Some(55 + ((index + 1) * 25 / ordered_languages.len()) as u8),
            "Validated subtitle timing",
            Some(source_language.clone()),
            Some(segments.clone()),
        );
    }

    if options.mux_output {
        require_available(&capabilities.mkvmerge, "MKVToolNix mkvmerge")?;
        update_ai_job(
            inner_arc,
            app,
            &job.id,
            "running",
            "muxing",
            Some(85),
            "Muxing soft subtitle tracks without transcoding",
            Some(source_language.clone()),
            None,
        );
        let engine = PathBuf::from(
            capabilities
                .mkvmerge
                .path
                .ok_or("mkvmerge path is missing")?,
        );
        let final_path = unique_path(
            Path::new(&options.output_directory),
            &safe_stem(Path::new(&job.video_path)),
            "mkv",
        );
        mux_subtitles(
            &engine,
            Path::new(&job.video_path),
            &subtitle_paths,
            &ordered_languages,
            options,
            &final_path,
            inner_arc,
            cancel_flag,
        )?;
        output_paths.push(final_path.to_string_lossy().to_string());
    }
    let all_segments = source_segments;
    update_ai_job(
        inner_arc,
        app,
        &job.id,
        "completed",
        "completed",
        Some(100),
        "Generated and validated locally",
        Some(source_language),
        Some(all_segments),
    );
    {
        let mut inner = inner_arc.lock().map_err(|_| "State lock failed")?;
        if let Some(snapshot) = inner.ai_jobs.get_mut(&job.id) {
            snapshot.subtitle_paths = subtitle_paths;
            snapshot.output_paths = output_paths;
        }
        if let Some(snapshot) = inner.ai_jobs.get(&job.id).cloned() {
            emit_ai_job(app, &snapshot);
        }
    }
    let _ = fs::remove_file(wav);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn translate_segments(
    inner_arc: &Arc<Mutex<InnerState>>,
    translator: &ToolStatus,
    model: &AiModelStatus,
    source_segments: &[SubtitleSegment],
    source_language: &str,
    target_language: &str,
    cache_root: &Path,
    cancel_flag: Arc<AtomicBool>,
) -> Result<Vec<SubtitleSegment>, String> {
    let helper = translator
        .path
        .as_ref()
        .ok_or("Translator helper path is missing")?;
    let input_path = cache_root.join(format!("translate-{target_language}.json"));
    let output_path = cache_root.join(format!("translate-{target_language}.out.json"));
    let payload = json!({
        "modelPath": model.path,
        "sourceLanguage": nllb_code(source_language),
        "targetLanguage": nllb_code(target_language),
        "segments": source_segments.iter().map(|segment| json!({ "id": segment.id, "text": segment.source_text })).collect::<Vec<_>>(),
    });
    atomic_write(
        &input_path,
        serde_json::to_string(&payload)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    let process = run_process(
        inner_arc,
        helper,
        &[
            "--input-json",
            &input_path.to_string_lossy(),
            "--output-json",
            &output_path.to_string_lossy(),
        ],
        cancel_flag,
    )?;
    ensure_process_succeeded(process, "offline translation")?;
    let bytes =
        fs::read(&output_path).map_err(|error| format!("Translator output is missing: {error}"))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Invalid translator JSON: {error}"))?;
    let translated = value
        .get("segments")
        .and_then(Value::as_array)
        .ok_or("Translator output has no segments")?;
    if translated.len() != source_segments.len() {
        return Err(
            "Translator returned a different number of segments; timestamps were not guessed"
                .to_string(),
        );
    }
    source_segments
        .iter()
        .zip(translated)
        .map(|(source, translated)| {
            let text = translated
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            if text.is_empty() {
                return Err(format!("Translator returned empty text for {}", source.id));
            }
            Ok(SubtitleSegment {
                id: source.id.clone(),
                start_ms: source.start_ms,
                end_ms: source.end_ms,
                source_text: source.source_text.clone(),
                text,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn mux_subtitles(
    engine: &Path,
    video: &Path,
    subtitle_paths: &[String],
    languages: &[String],
    options: &AiSubtitleOptions,
    final_path: &Path,
    inner_arc: &Arc<Mutex<InnerState>>,
    cancel_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    let temp = final_path.with_extension("partial.mkv");
    let mut args = vec![
        "--gui-mode".to_string(),
        "-o".to_string(),
        temp.to_string_lossy().to_string(),
    ];
    if !options.preserve_original_subtitle_tracks {
        args.push("--no-subtitles".to_string());
    }
    args.push(video.to_string_lossy().to_string());
    for (index, path) in subtitle_paths.iter().enumerate() {
        let language = languages
            .get(index)
            .cloned()
            .unwrap_or_else(|| "und".to_string());
        args.extend([
            "--language".to_string(),
            format!("0:{language}"),
            "--track-name".to_string(),
            format!("0:{language}"),
        ]);
        if options.default_language.as_deref() == Some(language.as_str())
            || (options.default_language.is_none() && index == 0)
        {
            args.extend(["--default-track-flag".to_string(), "0:yes".to_string()]);
        } else {
            args.extend(["--default-track-flag".to_string(), "0:no".to_string()]);
        }
        args.push(path.clone());
    }
    let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
    let result = run_process(inner_arc, &engine.to_string_lossy(), &refs, cancel_flag)?;
    ensure_process_succeeded(result, "mkvmerge")?;
    if !super::verify_output(engine, &temp) {
        let _ = fs::remove_file(&temp);
        return Err("Muxed MKV failed track verification".to_string());
    }
    fs::rename(&temp, final_path).map_err(|error| error.to_string())
}

fn probe_media_path(app: &AppHandle, path: &Path) -> Result<MediaProbe, String> {
    if !path.is_file() {
        return Err(format!("Media file does not exist: {}", path.display()));
    }
    let ffprobe = find_tool_status(app, &["ffprobe.exe", "ffprobe"], "ffprobe");
    require_available(&ffprobe, "ffprobe")?;
    let output = super::hidden_command(ffprobe.path.as_ref().ok_or("ffprobe path is missing")?)
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            &path.to_string_lossy(),
        ])
        .output()
        .map_err(|error| format!("Could not run ffprobe: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let parsed: ProbeResponse = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Invalid ffprobe output: {error}"))?;
    let audio_tracks = parsed
        .streams
        .into_iter()
        .filter(|stream| stream.codec_type.as_deref() == Some("audio"))
        .map(|stream| AudioTrack {
            index: stream.index.unwrap_or(0),
            codec: stream.codec_name.unwrap_or_else(|| "unknown".to_string()),
            language: stream.tags.and_then(|tags| tags.language),
            channels: stream.channels,
            sample_rate: stream.sample_rate.and_then(|value| value.parse().ok()),
        })
        .collect();
    let duration_ms = parsed
        .format
        .and_then(|format| format.duration)
        .and_then(|value| value.parse::<f64>().ok())
        .map(|seconds| (seconds * 1_000.0).round() as u64);
    Ok(MediaProbe {
        duration_ms,
        audio_tracks,
    })
}

fn discover_models(app: &AppHandle, translator_available: bool) -> Vec<AiModelStatus> {
    let root = app
        .path()
        .app_data_dir()
        .ok()
        .map(|path| path.join("models"));
    let whisper_root = root.clone().map(|path| path.join("whisper"));
    let translation_root =
        root.map(|path| path.join("translation").join("nllb-200-distilled-600M"));
    let mut models = Vec::new();
    for (id, name, ram) in [
        ("whisper-small", "Whisper Small multilingual", "~852 MB"),
        ("whisper-base", "Whisper Base multilingual", "~388 MB"),
    ] {
        let path = whisper_root.as_ref().map(|root| {
            root.join(format!(
                "ggml-{}.bin",
                id.strip_prefix("whisper-").unwrap_or(id)
            ))
        });
        let installed = path.as_ref().is_some_and(|path| path.is_file());
        models.push(AiModelStatus {
            id: id.to_string(),
            kind: "asr".to_string(),
            name: name.to_string(),
            installed,
            ready: installed,
            languages: vec!["multilingual".to_string()],
            license: "MIT (whisper.cpp runtime); model terms follow upstream Whisper model files"
                .to_string(),
            source: "https://github.com/ggml-org/whisper.cpp".to_string(),
            size_bytes: path
                .as_ref()
                .and_then(|path| fs::metadata(path).ok())
                .map(|meta| meta.len()),
            path: path
                .map(|path| path.to_string_lossy().to_string())
                .filter(|path| Path::new(path).is_file()),
            ram_estimate: ram.to_string(),
            message: if installed {
                "Installed; ready for CPU inference".to_string()
            } else {
                "Import a verified ggml model file".to_string()
            },
        });
    }
    let installed =
        translation_root.as_ref().is_some_and(|path| path.is_dir()) && translator_available;
    models.push(AiModelStatus {
        id: "nllb-200-distilled-600M".to_string(),
        kind: "translation".to_string(),
        name: "NLLB-200 distilled 600M (optional)".to_string(),
        installed,
        ready: installed,
        languages: vec!["196 FLORES languages".to_string()],
        license: "CC-BY-NC-4.0; non-commercial; not bundled".to_string(),
        source: "https://huggingface.co/facebook/nllb-200-distilled-600M".to_string(),
        size_bytes: translation_root.as_ref().map(|path| directory_size(path)),
        path: translation_root
            .map(|path| path.to_string_lossy().to_string())
            .filter(|path| Path::new(path).is_dir()),
        ram_estimate: "Unverified; plan for >2 GB working memory".to_string(),
        message: if installed {
            "Installed with local translator helper".to_string()
        } else {
            "Optional user-imported model; not redistributable by MuxFlow".to_string()
        },
    });
    models
}

fn find_tool_status(app: &AppHandle, names: &[&str], label: &str) -> ToolStatus {
    let mut candidates = Vec::new();
    if let Ok(resource) = app.path().resource_dir() {
        for name in names {
            candidates.push(resource.join("ai").join("bin").join(name));
            candidates.push(resource.join(name));
        }
    }
    if let Ok(config) = app.path().app_config_dir() {
        for name in names {
            candidates.push(config.join("tools").join(name));
        }
    }
    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            for name in names {
                candidates.push(parent.join(name));
            }
        }
    }
    for candidate in candidates {
        if candidate.is_file() {
            return tested_tool(candidate, label);
        }
    }
    for name in names {
        if let Ok(output) = super::hidden_command(name)
            .arg(version_argument(label))
            .output()
        {
            if output.status.success() {
                return ToolStatus {
                    available: true,
                    path: Some((*name).to_string()),
                    version: Some(first_line(&output.stdout)),
                    message: format!("{label} available on PATH"),
                };
            }
        }
    }
    ToolStatus {
        available: false,
        path: None,
        version: None,
        message: format!("{label} was not found"),
    }
}

fn tested_tool(path: PathBuf, label: &str) -> ToolStatus {
    match super::hidden_command(&path)
        .arg(version_argument(label))
        .output()
    {
        Ok(output) if output.status.success() => ToolStatus {
            available: true,
            path: Some(path.to_string_lossy().to_string()),
            version: Some(first_line(&output.stdout)),
            message: format!("{label} is ready"),
        },
        Ok(output) => ToolStatus {
            available: false,
            path: Some(path.to_string_lossy().to_string()),
            version: None,
            message: format!(
                "{label} was found but rejected --version: {}",
                first_line(&output.stderr)
            ),
        },
        Err(error) => ToolStatus {
            available: false,
            path: Some(path.to_string_lossy().to_string()),
            version: None,
            message: format!("{label} could not start: {error}"),
        },
    }
}

fn version_argument(label: &str) -> &'static str {
    if matches!(label, "FFmpeg" | "ffprobe") {
        "-version"
    } else {
        "--version"
    }
}

fn run_process(
    inner_arc: &Arc<Mutex<InnerState>>,
    program: &str,
    args: &[&str],
    cancel_flag: Arc<AtomicBool>,
) -> Result<ProcessResult, String> {
    let mut child = super::hidden_command(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start {program}: {error}"))?;
    if let Ok(mut inner) = inner_arc.lock() {
        inner.active_pid = Some(child.id());
    }
    let mut canceled = false;
    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            canceled = true;
            let _ = child.kill();
            break;
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(150)),
            Err(error) => {
                let _ = child.kill();
                if let Ok(mut inner) = inner_arc.lock() {
                    inner.active_pid = None;
                }
                return Err(format!("Could not monitor {program}: {error}"));
            }
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("Could not collect {program} output: {error}"))?;
    if let Ok(mut inner) = inner_arc.lock() {
        inner.active_pid = None;
    }
    Ok(ProcessResult {
        success: output.status.success(),
        canceled,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn ensure_process_succeeded(result: ProcessResult, label: &str) -> Result<(), String> {
    if result.canceled {
        return Err("Canceled by user".to_string());
    }
    if result.success {
        return Ok(());
    }
    let detail = if result.stderr.trim().is_empty() {
        result.stdout
    } else {
        result.stderr
    };
    Err(format!(
        "{label} failed: {}",
        detail.trim().chars().take(500).collect::<String>()
    ))
}

#[allow(clippy::too_many_arguments)]
fn update_ai_job(
    inner_arc: &Arc<Mutex<InnerState>>,
    app: &AppHandle,
    id: &str,
    status: &str,
    stage: &str,
    percent: Option<u8>,
    message: &str,
    source_language: Option<String>,
    segments: Option<Vec<SubtitleSegment>>,
) {
    if let Ok(mut inner) = inner_arc.lock() {
        if let Some(job) = inner.ai_jobs.get_mut(id) {
            job.status = status.to_string();
            job.stage = stage.to_string();
            job.percent = percent;
            job.message = message.to_string();
            if source_language.is_some() {
                job.source_language = source_language;
            }
            if segments.is_some() {
                job.segments = segments;
            }
            if status == "failed" {
                job.last_error = Some(message.to_string());
                job.error_code = Some("AI_GENERATION_FAILED".to_string());
            }
            if status == "completed" {
                job.last_error = None;
                job.error_code = None;
            }
            let snapshot = job.clone();
            emit_ai_job(app, &snapshot);
        }
    }
}

fn emit_ai_job(app: &AppHandle, job: &AiJobSnapshot) {
    let _ = app.emit("muxflow://ai-job", job);
}
fn require_available(tool: &ToolStatus, label: &str) -> Result<(), String> {
    if tool.available {
        Ok(())
    } else {
        Err(format!("{label} is unavailable: {}", tool.message))
    }
}
fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}
fn whisper_code(code: &str) -> &str {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(candidate, _, _, _)| *candidate == code)
        .map(|(_, _, whisper, _)| *whisper)
        .unwrap_or(code)
}
fn nllb_code(code: &str) -> &str {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(candidate, _, _, _)| *candidate == code)
        .map(|(_, _, _, nllb)| *nllb)
        .unwrap_or(code)
}
fn language_from_whisper(code: &str) -> String {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(_, _, whisper, _)| *whisper == code)
        .map(|(code, _, _, _)| (*code).to_string())
        .unwrap_or_else(|| "und".to_string())
}
fn detect_language(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    value
        .get("result")
        .and_then(|result| result.get("language"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            value
                .get("language")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
}

fn parse_generated_subtitles(path: &Path, contents: &str) -> Result<Vec<SubtitleSegment>, String> {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
    {
        "vtt" => parse_vtt(contents),
        _ => parse_srt(contents),
    }
}
fn safe_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("output")
        .chars()
        .map(|value| {
            if "<>:\"/\\|?*".contains(value) {
                '_'
            } else {
                value
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}
fn unique_path(directory: &Path, stem: &str, extension: &str) -> PathBuf {
    let initial = directory.join(format!("{stem}.{extension}"));
    if !initial.exists() {
        return initial;
    }
    let mut index = 2;
    loop {
        let candidate = directory.join(format!("{stem} ({index}).{extension}"));
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = path.with_extension(format!(
        "{}.partial",
        path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("tmp")
    ));
    fs::write(&temp, bytes).map_err(|error| error.to_string())?;
    fs::rename(temp, path).map_err(|error| error.to_string())
}
fn directory_size(path: &Path) -> u64 {
    fs::read_dir(path)
        .ok()
        .into_iter()
        .flat_map(|entries| entries.flatten())
        .map(|entry| entry.path())
        .map(|path| {
            if path.is_dir() {
                directory_size(&path)
            } else {
                fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
            }
        })
        .sum()
}
fn copy_directory(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    for entry in fs::read_dir(source)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            copy_directory(&from, &to)?;
        } else {
            fs::copy(from, to).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
