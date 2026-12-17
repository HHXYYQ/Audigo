//! 在线歌曲下载到本地。
//!
//! 流程：取最高可用直链 → 流式写 `.part` → 完成后改名 → 写 `downloads` 表。
//! 进度通过 `download://progress` 事件推给前端，不阻塞命令调用。

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::AsyncWriteExt;

use audigo_core::db::DownloadRow;
use audigo_core::settings as settings_io;
use audigo_core::util::now_ms;
use source_kugou::Quality;

use crate::kugou::cover_url;
use crate::state::AppState as RootState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

fn default_download_dir(state: &RootState) -> Result<PathBuf, String> {
    state
        .settings_path
        .parent()
        .map(|p| p.join("downloads"))
        .ok_or_else(|| "找不到应用数据目录".to_string())
}

/// 设置里填了就用自定义目录，否则用应用数据目录/downloads。
fn download_dir(state: &RootState) -> Result<PathBuf, String> {
    let settings = settings_io::load(&state.settings_path);
    let custom = settings.download_dir.trim();
    if custom.is_empty() {
        default_download_dir(state)
    } else {
        Ok(PathBuf::from(custom))
    }
}

#[tauri::command]
pub fn downloads_dir(state: State<'_, RootState>) -> CmdResult<String> {
    let dir = download_dir(&state)?.to_string_lossy().to_string();
    // Windows 的 verbatim 前缀只用于内部路径，展示给用户时去掉。
    Ok(dir.strip_prefix(r"\\?\").unwrap_or(&dir).to_string())
}

#[tauri::command]
pub fn open_downloads_dir(app: AppHandle, state: State<'_, RootState>) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let dir = download_dir(&state)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<String>)
        .map_err(err)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    hash: String,
    album_audio_id: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: i64,
    cover_url: String,
    path: String,
    quality: String,
    bitrate: i64,
    size_bytes: i64,
    created_at: i64,
}

impl From<DownloadRow> for DownloadItem {
    fn from(row: DownloadRow) -> Self {
        Self {
            hash: row.hash,
            album_audio_id: row.album_audio_id,
            title: row.title,
            artist: row.artist,
            album: row.album,
            duration_ms: row.duration_ms,
            cover_url: row.cover_url,
            path: row.path,
            quality: row.quality,
            bitrate: row.bitrate,
            size_bytes: row.size_bytes,
            created_at: row.created_at,
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    hash: String,
    title: String,
    /// downloading / done / error
    status: String,
    received: u64,
    total: u64,
    error: String,
}

/// 开始下载。立刻返回，真正的传输在后台任务里跑。
#[tauri::command]
pub async fn kugou_download(
    app: AppHandle,
    state: State<'_, RootState>,
    track_id: i64,
) -> CmdResult<DownloadItem> {
    let (meta, snapshot) = {
        let g = state.kugou.0.lock().map_err(err)?;
        let meta = g
            .catalog
            .get(&track_id)
            .cloned()
            .ok_or_else(|| "这首歌的元信息已失效，请重新搜索".to_string())?;
        (meta, g.state.clone())
    };

    // 已经下过就直接返回
    {
        let db = state.db.lock().map_err(err)?;
        if let Some(path) = db.download_path(&meta.hash).map_err(err)? {
            if Path::new(&path).exists() {
                let rows = db.downloads().map_err(err)?;
                if let Some(row) = rows.into_iter().find(|r| r.hash == meta.hash) {
                    return Ok(row.into());
                }
            }
        }
    }

    let dir = download_dir(&state)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let settings = settings_io::load(&state.settings_path);
    let quality_chain = Quality::chain_for(&settings.preferred_quality).to_vec();

    let placeholder = DownloadItem {
        hash: meta.hash.clone(),
        album_audio_id: meta.album_audio_id.clone(),
        title: meta.title.clone(),
        artist: meta.artist.clone(),
        album: meta.album.clone(),
        duration_ms: meta.duration_ms,
        cover_url: meta.cover_url.clone(),
        path: String::new(),
        quality: String::new(),
        bitrate: 0,
        size_bytes: 0,
        created_at: now_ms(),
    };

    let hash = meta.hash.clone();
    let title = meta.title.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = handle.emit(
            "download://progress",
            DownloadProgress {
                hash: hash.clone(),
                title: title.clone(),
                status: "downloading".into(),
                received: 0,
                total: 0,
                error: String::new(),
            },
        );

        if let Err(e) = run_download(handle.clone(), snapshot, meta, dir, quality_chain).await {
            let _ = handle.emit(
                "download://progress",
                DownloadProgress {
                    hash,
                    title,
                    status: "error".into(),
                    received: 0,
                    total: 0,
                    error: e,
                },
            );
        }
    });

    Ok(placeholder)
}

/// 临时文件守卫：传输中断（网络错误、写盘失败、取消）时自动删掉 `.part`，
/// 避免每次失败都留下几十 MB 的半成品占空间。成功改名后解除。
struct PartGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for PartGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

async fn run_download(
    app: AppHandle,
    snapshot: source_kugou::State,
    meta: crate::kugou::OnlineMeta,
    dir: PathBuf,
    quality_chain: Vec<Quality>,
) -> Result<(), String> {
    let client = snapshot.client().map_err(err)?;
    let play = client
        .best_play_url_with(&meta.hash, &meta.album_audio_id, &quality_chain)
        .await
        .map_err(err)?
        .ok_or_else(|| "没有拿到可用播放地址".to_string())?;

    let ext = if play.ext.is_empty() {
        "mp3".to_string()
    } else {
        play.ext.trim_start_matches('.').to_string()
    };
    let final_path = dir.join(format!("{}.{ext}", meta.hash));
    let part_path = dir.join(format!("{}.{ext}.part", meta.hash));

    let resp = reqwest::Client::new()
        .get(&play.url)
        .send()
        .await
        .map_err(err)?;
    if !resp.status().is_success() {
        return Err(format!("下载失败：HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(play.size);
    let mut file = tokio::fs::File::create(&part_path).await.map_err(err)?;
    let mut guard = PartGuard {
        path: part_path.clone(),
        armed: true,
    };
    let mut received: u64 = 0;
    let mut last_emit: u64 = 0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(err)?;
        file.write_all(&bytes).await.map_err(err)?;
        received += bytes.len() as u64;
        if received - last_emit > 512 * 1024 {
            last_emit = received;
            let _ = app.emit(
                "download://progress",
                DownloadProgress {
                    hash: meta.hash.clone(),
                    title: meta.title.clone(),
                    status: "downloading".into(),
                    received,
                    total,
                    error: String::new(),
                },
            );
        }
    }
    file.flush().await.map_err(err)?;
    drop(file);
    tokio::fs::rename(&part_path, &final_path)
        .await
        .map_err(err)?;
    guard.armed = false;

    let size = std::fs::metadata(&final_path)
        .map(|m| m.len())
        .unwrap_or(received);
    let row = DownloadRow {
        hash: meta.hash.clone(),
        album_audio_id: meta.album_audio_id.clone(),
        title: meta.title.clone(),
        artist: meta.artist.clone(),
        album: meta.album.clone(),
        duration_ms: meta.duration_ms,
        cover_url: cover_url(&meta.cover_url),
        path: final_path.to_string_lossy().to_string(),
        quality: play.quality.label().to_string(),
        bitrate: play.bitrate as i64,
        size_bytes: size as i64,
        created_at: now_ms(),
    };
    {
        let state = app.state::<RootState>();
        let db = state.db.lock().map_err(err)?;
        db.upsert_download(&row).map_err(err)?;
    }

    let _ = app.emit(
        "download://progress",
        DownloadProgress {
            hash: meta.hash,
            title: meta.title,
            status: "done".into(),
            received: size,
            total: size,
            error: String::new(),
        },
    );
    Ok(())
}

#[tauri::command]
pub fn downloads_list(state: State<'_, RootState>) -> CmdResult<Vec<DownloadItem>> {
    let db = state.db.lock().map_err(err)?;
    let rows = db.downloads().map_err(err)?;
    Ok(rows.into_iter().map(DownloadItem::from).collect())
}

#[tauri::command]
pub fn download_delete(state: State<'_, RootState>, hash: String) -> CmdResult<()> {
    let db = state.db.lock().map_err(err)?;
    if let Some(path) = db.delete_download(&hash).map_err(err)? {
        if !path.is_empty() {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn download_path(state: State<'_, RootState>, hash: String) -> CmdResult<Option<String>> {
    let db = state.db.lock().map_err(err)?;
    db.download_path(&hash).map_err(err)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ClearDownloadsResult {
    removed: u32,
    freed_bytes: u64,
}

/// 清空全部下载：先删文件，再清表。数据库清空后即使个别文件删不掉也不会再出现在列表里。
#[tauri::command]
pub fn downloads_clear(state: State<'_, RootState>) -> CmdResult<ClearDownloadsResult> {
    let paths = {
        let db = state.db.lock().map_err(err)?;
        db.clear_downloads().map_err(err)?
    };
    let removed = paths.len() as u32;
    let mut freed_bytes = 0u64;
    for path in paths {
        if path.is_empty() {
            continue;
        }
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if std::fs::remove_file(&path).is_ok() {
            freed_bytes += size;
        }
    }
    Ok(ClearDownloadsResult {
        removed,
        freed_bytes,
    })
}
