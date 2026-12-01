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
