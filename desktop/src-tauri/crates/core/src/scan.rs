use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use walkdir::WalkDir;

use crate::db::{Db, TrackRow};
use crate::model::{ScanProgress, ScanResult};
use crate::tags;
use crate::util::{is_audio_file, now_ms, track_id};
use crate::Result;

/// 目录扫描：两阶段（发现 / 解析），全程通过回调上报进度。
pub fn scan(
    dirs: &[String],
    db: &mut Db,
    mut progress: impl FnMut(ScanProgress),
) -> Result<ScanResult> {
    let mut report = |phase: &str, done: u64, total: u64, added: u64| {
        progress(ScanProgress {
            phase: phase.to_string(),
            done,
            total,
            added,
        })
    };

    report("discover", 0, 0, 0);

    let counter = Arc::new(AtomicUsize::new(0));
    let mut files: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let root = Path::new(dir);
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.into_path();
            if !is_audio_file(&path) {
                continue;
            }
            files.push(path);
            let n = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(200) {
                report("discover", n as u64, 0, 0);
            }
        }
    }

    let total = files.len() as u64;
    report("discover", total, total, 0);

    let existing = db.existing()?;
    let mut added = 0i64;
    let mut updated = 0i64;
    let mut skipped = 0i64;

    for (i, path) in files.iter().enumerate() {
        let path_str = path.to_string_lossy().to_string();
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let size = meta.len() as i64;

        if let Some((old_mtime, old_size)) = existing.get(&path_str) {
            if *old_mtime == mtime && *old_size == size {
                skipped += 1;
                if (i as u64).is_multiple_of(50) {
                    report("parse", i as u64 + 1, total, added as u64);
                }
                continue;
            }
            updated += 1;
        } else {
            added += 1;
        }

        let info = tags::read(path);
        let row = TrackRow {
            id: track_id(&path_str),
            path: path_str,
            title: info.title,
            artist: info.artist,
            album: info.album,
            duration_ms: info.duration_ms,
            format: tags::format_of(path),
            sample_rate: info.sample_rate,
            bit_depth: info.bit_depth,
            bitrate: info.bitrate,
            cover_hash: info.cover_hash,
            mtime,
            size_bytes: size,
        };
        db.upsert(&row)?;

        if (i as u64).is_multiple_of(5) || i as u64 + 1 == total {
            report("parse", i as u64 + 1, total, added as u64);
        }
    }

    let _ = now_ms();
    report("done", total, total, added as u64);

    Ok(ScanResult {
        added,
        updated,
        skipped,
        total: total as i64,
    })
}
