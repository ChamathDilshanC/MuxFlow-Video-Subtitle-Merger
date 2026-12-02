use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedFile {
    pub id: String,
    pub path: String,
    pub display_name: String,
    pub kind: String,
    pub size_bytes: u64,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub series_key: Option<String>,
    pub media_format: String,
    pub import_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub video_id: String,
    pub subtitle_ids: Vec<String>,
    pub status: String,
    pub match_method: String,
    pub reason: Option<String>,
    pub manually_approved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeOptions {
    pub output_directory: String,
    pub language_code: String,
    pub mark_subtitle_default: bool,
    pub preserve_original_subtitle_tracks: bool,
    pub collision_policy: String,
    pub naming_pattern: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeJob {
    pub id: String,
    pub video_id: String,
    pub status: String,
    pub percent: Option<u8>,
    pub message: Option<String>,
    pub output_path: Option<String>,
    pub error_code: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub jobs: Vec<MergeJob>,
    pub stop_after_current: bool,
    pub canceled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub output_directory: String,
    pub language_code: String,
    pub mark_subtitle_default: bool,
    pub preserve_original_subtitle_tracks: bool,
    pub collision_policy: String,
    pub naming_pattern: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageOption {
    pub code: String,
    pub label: String,
    pub whisper_code: String,
    pub nllb_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelStatus {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub installed: bool,
    pub ready: bool,
    pub languages: Vec<String>,
    pub license: String,
    pub source: String,
    pub path: Option<String>,
    pub size_bytes: Option<u64>,
    pub ram_estimate: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCapabilities {
    pub ffmpeg: ToolStatus,
    pub ffprobe: ToolStatus,
    pub whisper: ToolStatus,
    pub translator: ToolStatus,
    pub mkvmerge: ToolStatus,
    pub models: Vec<AiModelStatus>,
    pub languages: Vec<LanguageOption>,
    pub recommended_threads: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    pub index: u32,
    pub codec: String,
    pub language: Option<String>,
    pub channels: Option<u32>,
    pub sample_rate: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbe {
    pub duration_ms: Option<u64>,
    pub audio_tracks: Vec<AudioTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleSegment {
    pub id: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub source_text: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSubtitleOptions {
    pub audio_track_index: Option<u32>,
    pub source_language: String,
    pub target_languages: Vec<String>,
    pub model_id: String,
    pub translation_model_id: Option<String>,
    pub output_directory: String,
    pub output_format: String,
    pub include_original: bool,
    pub mux_output: bool,
    pub preserve_original_subtitle_tracks: bool,
    pub default_language: Option<String>,
    pub cpu_threads: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiJobSnapshot {
    pub id: String,
    pub video_path: String,
    pub status: String,
    pub stage: String,
    pub percent: Option<u8>,
    pub message: String,
    pub source_language: Option<String>,
    pub target_languages: Vec<String>,
    pub subtitle_paths: Vec<String>,
    pub output_paths: Vec<String>,
    pub segments: Option<Vec<SubtitleSegment>>,
    pub error_code: Option<String>,
    pub last_error: Option<String>,
}
