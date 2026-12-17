use serde::{Deserialize, Serialize};

/// 与 desktop/src/api/types.ts 一一对应，改一处必须改另一处。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub format: Option<String>,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub bitrate: Option<i64>,
    pub cover_hash: Option<String>,
    pub added_at: i64,
    pub play_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub offset: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub status: String,
    pub track_id: Option<i64>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub volume: i64,
    pub muted: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionTick {
    pub position_ms: i64,
    /// 前端用来做时钟锚点的本地时间戳，这里给 Unix 毫秒
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricDoc {
    pub lines: Vec<LyricLine>,
    pub translation: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub phase: String,
    pub done: u64,
    pub total: u64,
    pub added: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub added: i64,
    pub updated: i64,
    pub skipped: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub id: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: String,
    pub music_dirs: Vec<String>,
    pub volume: i64,
    pub output_device: Option<String>,
    pub cache_limit_mb: i64,
    pub show_desktop_lyrics: bool,
    pub show_taskbar_lyrics: bool,
    pub lyric_font_size: i64,
    pub lyric_color: String,
    /// ask / minimize / exit
    pub close_action: String,
    pub start_minimized: bool,
    /// flac / 320 / 128，取不到高音质会自动向下降级
    pub preferred_quality: String,
    /// 一首歌播完后是否自动切下一首
    pub auto_next: bool,
    /// 空字符串表示默认的「应用数据目录/downloads」
    pub download_dir: String,
    /// 在线播放缓存开关
    pub cache_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            music_dirs: Vec::new(),
            volume: 80,
            output_device: None,
            cache_limit_mb: 1024,
            show_desktop_lyrics: false,
            show_taskbar_lyrics: false,
            lyric_font_size: 36,
            lyric_color: "#00a6ff".into(),
            close_action: "ask".into(),
            start_minimized: false,
            preferred_quality: "flac".into(),
            auto_next: true,
            download_dir: String::new(),
            cache_enabled: true,
        }
    }
}
