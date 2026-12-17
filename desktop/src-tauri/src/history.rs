//! 播放历史：本机 SQLite 存一份快照，最近播放页按时间倒序读。
//!
//! 在线曲目只存 `hash + album_audio_id`，每次读历史时重新分配稳定的负数 id
//! 并登记进 `catalog`，这样播放、歌词、收藏都能像刚搜出来一样工作。

use serde::{Deserialize, Serialize};
use tauri::State;

use audigo_core::db::PlayRow;
use audigo_core::util::now_ms;

use crate::kugou::{online_id, OnlineMeta};
use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

/// 前端 Track 的子集，多带了 source/hash 这些在线字段。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecord {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    path: String,
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: String,
    #[serde(default)]
    duration_ms: i64,
    format: Option<String>,
    bitrate: Option<i64>,
    cover_hash: Option<String>,
    cover_url: Option<String>,
    source: Option<String>,
    hash: Option<String>,
    album_audio_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryTrack {
    id: i64,
    path: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: i64,
    format: Option<String>,
    sample_rate: Option<i64>,
    bit_depth: Option<i64>,
    bitrate: Option<i64>,
    cover_hash: Option<String>,
    added_at: i64,
    play_count: i64,
    source: String,
    hash: Option<String>,
    album_audio_id: Option<String>,
    cover_url: Option<String>,
    played_at: i64,
}

fn is_online(record: &PlayRecord) -> bool {
    record.source.as_deref() == Some("kugou")
}

fn history_key(record: &PlayRecord) -> String {
    if is_online(record) {
        format!(
            "kugou:{}",
            record.hash.clone().unwrap_or_default().to_uppercase()
        )
    } else {
        format!("local:{}", record.path)
    }
}

#[tauri::command]
pub fn record_play(state: State<'_, AppState>, track: PlayRecord) -> CmdResult<()> {
    if track.title.trim().is_empty() {
        return Ok(());
    }
    let online = is_online(&track);
    if online && track.hash.clone().unwrap_or_default().is_empty() {
        return Ok(());
    }
    if !online && track.path.is_empty() {
        return Ok(());
    }

    let row = PlayRow {
        key: history_key(&track),
        source: if online {
            "kugou".into()
        } else {
            "local".into()
        },
        track_id: if online { 0 } else { track.id },
        path: if online { String::new() } else { track.path },
        hash: track.hash.unwrap_or_default().to_uppercase(),
        album_audio_id: track.album_audio_id.unwrap_or_default(),
        title: track.title,
        artist: track.artist,
        album: track.album,
        duration_ms: track.duration_ms,
        format: track.format,
        bitrate: track.bitrate,
        cover_hash: track.cover_hash,
        cover_url: track.cover_url.unwrap_or_default(),
        played_at: now_ms(),
        play_count: 1,
    };

    let db = state.db.lock().map_err(err)?;
    db.record_play(&row).map_err(err)
}

#[tauri::command]
pub fn recent_tracks(state: State<'_, AppState>, limit: i64) -> CmdResult<Vec<HistoryTrack>> {
    let rows = {
        let db = state.db.lock().map_err(err)?;
        db.recent_plays(limit).map_err(err)?
    };

    let mut out = Vec::with_capacity(rows.len());
    let mut store = state.kugou.0.lock().map_err(err)?;
    for row in rows {
        if row.source == "kugou" && !row.hash.is_empty() {
            let id = online_id(&row.hash);
            store.catalog.insert(
                id,
                OnlineMeta {
                    hash: row.hash.clone(),
                    album_audio_id: row.album_audio_id.clone(),
                    duration_ms: row.duration_ms,
                    title: row.title.clone(),
                    artist: row.artist.clone(),
                    album: row.album.clone(),
                    cover_url: row.cover_url.clone(),
                },
            );
            out.push(HistoryTrack {
                id,
                path: String::new(),
                title: row.title,
                artist: row.artist,
                album: row.album,
                duration_ms: row.duration_ms,
                format: row.format,
                sample_rate: None,
                bit_depth: None,
                bitrate: row.bitrate,
                cover_hash: None,
                added_at: row.played_at,
                play_count: row.play_count,
                source: "kugou".into(),
                hash: Some(row.hash),
                album_audio_id: Some(row.album_audio_id),
                cover_url: Some(row.cover_url).filter(|s| !s.is_empty()),
                played_at: row.played_at,
            });
        } else {
            out.push(HistoryTrack {
                id: row.track_id,
                path: row.path,
                title: row.title,
                artist: row.artist,
                album: row.album,
                duration_ms: row.duration_ms,
                format: row.format,
                sample_rate: None,
                bit_depth: None,
                bitrate: row.bitrate,
                cover_hash: row.cover_hash,
                added_at: row.played_at,
                play_count: row.play_count,
                source: "local".into(),
                hash: None,
                album_audio_id: None,
                cover_url: None,
                played_at: row.played_at,
            });
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> CmdResult<()> {
    let db = state.db.lock().map_err(err)?;
    db.clear_history().map_err(err)
}
