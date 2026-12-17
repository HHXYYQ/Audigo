//! 标签读取。lofty 负责 mp3/flac/m4a/ogg 等，读不到就退回文件名推断，
//! 保证「扫描一定能入库」，不会因为某个文件标签损坏而中断整次扫描。

use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;

use crate::util::{extension_of, fnv1a};

#[derive(Debug, Clone, Default)]
pub struct TagInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub bitrate: Option<i64>,
    pub cover_hash: Option<String>,
}

pub fn read(path: &Path) -> TagInfo {
    let mut info = read_lofty(path).unwrap_or_default();

    if info.title.trim().is_empty() {
        info.title = guess_from_filename(path);
    }
    if info.artist.trim().is_empty() {
        info.artist = "未知歌手".into();
    }
    if info.album.trim().is_empty() {
        info.album = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("未知专辑")
            .to_string();
    }
    info
}

fn read_lofty(path: &Path) -> Option<TagInfo> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let props = tagged.properties();

    let duration_ms = props.duration().as_millis() as i64;
    let sample_rate = props.sample_rate().map(|v| v as i64);
    let bit_depth = props.bit_depth().map(|v| v as i64);
    let bitrate = props.audio_bitrate().map(|v| v as i64);

    let mut info = TagInfo {
        duration_ms,
        sample_rate,
        bit_depth,
        bitrate,
        ..Default::default()
    };

    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        info.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
        info.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
        info.album = tag.album().map(|s| s.to_string()).unwrap_or_default();
        if info.title.is_empty() {
            if let Some(name) = tag.get_string(&lofty::tag::ItemKey::TrackTitle) {
                info.title = name.to_string();
            }
        }
    }

    // 封面只记一个稳定 hash 当占位符，前端用它生成渐变封面，避免把图片塞进 SQLite
    if tagged
        .primary_tag()
        .and_then(|t| t.pictures().first())
        .is_some()
    {
        info.cover_hash = Some(format!("{:016x}", fnv1a(&path.to_string_lossy())));
    }

    if info.duration_ms == 0 {
        info.duration_ms = 0;
    }
    Some(info)
}

fn guess_from_filename(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未知曲目");
    // 常见命名： "01. 歌手 - 歌名" / "歌手 - 歌名"
    let cleaned = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    cleaned
        .split(" - ")
        .last()
        .unwrap_or(cleaned)
        .trim()
        .to_string()
}

pub fn format_of(path: &Path) -> Option<String> {
    let ext = extension_of(path);
    if ext.is_empty() {
        None
    } else {
        Some(ext)
    }
}
