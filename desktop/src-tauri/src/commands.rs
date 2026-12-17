use std::path::{Path, PathBuf};
use std::sync::mpsc;

use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};

use audigo_core::model::{
    AppSettings, AudioDevice, LyricDoc, Page, PlayerState, ScanResult, Track,
};
use audigo_core::{audio, lyrics, settings as settings_io};

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

/* ---------------- 曲库 ---------------- */

#[tauri::command]
pub async fn scan_library(
    app: AppHandle,
    state: State<'_, AppState>,
    dirs: Vec<String>,
) -> CmdResult<ScanResult> {
    let mut db = state.db.lock().map_err(err)?;
    let handle = app.clone();
    let result = audigo_core::scan::scan(&dirs, &mut db, move |progress| {
        let _ = handle.emit("library://scan", &progress);
    })
    .map_err(err)?;
    Ok(result)
}

#[tauri::command]
pub fn page_tracks(
    state: State<'_, AppState>,
    offset: i64,
    limit: i64,
    sort: String,
) -> CmdResult<Page<Track>> {
    let db = state.db.lock().map_err(err)?;
    db.page(offset, limit.clamp(1, 2000), &sort).map_err(err)
}

#[tauri::command]
pub fn search_local(
    state: State<'_, AppState>,
    keyword: String,
    limit: i64,
) -> CmdResult<Vec<Track>> {
    let keyword = keyword.trim().to_string();
    if keyword.is_empty() {
        return Ok(Vec::new());
    }
    let db = state.db.lock().map_err(err)?;
    db.search(&keyword, limit.clamp(1, 500)).map_err(err)
}

#[tauri::command]
pub fn track_lyrics(state: State<'_, AppState>, track_id: i64) -> CmdResult<Option<LyricDoc>> {
    let path = {
        let db = state.db.lock().map_err(err)?;
        db.path_of(track_id).map_err(err)?
    };
    let Some(path) = path else {
        return Ok(None);
    };
    Ok(lyrics::load_for_audio(Path::new(&path)))
}

/* ---------------- 播放 ---------------- */

#[tauri::command]
pub fn player_state(state: State<'_, AppState>) -> PlayerState {
    state.player.snapshot()
}

#[tauri::command]
pub fn play(
    state: State<'_, AppState>,
    path: String,
    track_id: i64,
    start_ms: u64,
) -> CmdResult<()> {
    if !Path::new(&path).exists() {
        return Err(format!("文件不存在：{path}"));
    }
    let duration = {
        let db = state.db.lock().map_err(err)?;
        db.duration_of(track_id).map_err(err)?
    };
    state.player.play(path, track_id, start_ms, duration);
    Ok(())
}

#[tauri::command]
pub fn play_url(
    state: State<'_, AppState>,
    url: String,
    track_id: i64,
    start_ms: u64,
    duration_ms: i64,
    cache_key: Option<String>,
    cache_ext: Option<String>,
) -> CmdResult<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("不是有效的在线播放地址".into());
    }

    let settings = settings_io::load(&state.settings_path);
    let mut cache = None;
    let mut cached_file = None;
    if settings.cache_enabled {
        if let (Some(key), Some(ext)) = (cache_key, cache_ext) {
            let key: String = key
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            let ext: String = ext
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(5)
                .collect();
            if !key.is_empty() && !ext.is_empty() {
                let dir = state
                    .settings_path
                    .parent()
                    .map(|p| p.join("audio-cache"))
                    .ok_or_else(|| "找不到应用数据目录".to_string())?;
                std::fs::create_dir_all(&dir).map_err(err)?;
                trim_audio_cache(&dir, settings.cache_limit_mb);
                let final_path = dir.join(format!("{key}.{ext}"));
                if final_path.exists()
                    && std::fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0) > 4096
                {
                    // 命中缓存：任意起播位置都走本地文件（本地 seek 支持任意位置），
                    // 会话恢复从中间进度播的歌也能吃到缓存
                    cached_file = Some(final_path);
                } else if start_ms == 0 {
                    // 只从头播才边播边写；从中间开始写缓存会缺头部数据
                    let part_path = dir.join(format!("{key}.{ext}.part"));
                    let _ = std::fs::remove_file(&part_path);
                    cache = Some((part_path, final_path));
                }
            }
        }
    }

    if let Some(path) = cached_file {
        state.player.play(
            path.to_string_lossy().to_string(),
            track_id,
            start_ms,
            duration_ms,
        );
    } else {
        state
            .player
            .play_with_cache(url, track_id, start_ms, duration_ms, cache);
    }
    Ok(())
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// 缓存上限按文件修改时间淘汰最旧的。正在播放的文件可能删不掉，直接跳过。
fn trim_audio_cache(dir: &Path, limit_mb: i64) {
    let limit = (limit_mb.max(16) as u64) * 1024 * 1024;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf, u64)> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some((
                meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                entry.path(),
                meta.len(),
            ))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, _, size)| *size).sum();
    if total <= limit {
        return;
    }
    files.sort_by_key(|(time, _, _)| *time);
    for (_, path, size) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    audio_bytes: u64,
    mv_bytes: u64,
    total_bytes: u64,
}

fn audio_cache_dir(state: &AppState) -> Option<PathBuf> {
    state.settings_path.parent().map(|p| p.join("audio-cache"))
}

fn mv_cache_dir(state: &AppState) -> Option<PathBuf> {
    state.settings_path.parent().map(|p| p.join("mv-cache"))
}

#[tauri::command]
pub fn cache_info(state: State<'_, AppState>) -> CmdResult<CacheInfo> {
    let audio = audio_cache_dir(&state).map(|d| dir_size(&d)).unwrap_or(0);
    let mv = mv_cache_dir(&state).map(|d| dir_size(&d)).unwrap_or(0);
    Ok(CacheInfo {
        audio_bytes: audio,
        mv_bytes: mv,
        total_bytes: audio + mv,
    })
}

#[tauri::command]
pub fn clear_cache(state: State<'_, AppState>) -> CmdResult<u64> {
    let mut dirs = Vec::new();
    if let Some(dir) = audio_cache_dir(&state) {
        dirs.push(dir);
    }
    if let Some(dir) = mv_cache_dir(&state) {
        dirs.push(dir);
    }
    // 歌词缓存体积小，但"清空缓存"语义上应该全清
    if let Some(dir) = state
        .settings_path
        .parent()
        .map(|p| p.join("lyrics-cache"))
    {
        dirs.push(dir);
    }
    let mut freed = 0u64;
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.metadata().map(|m| m.is_file()).unwrap_or(false) {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(entry.path()).is_ok() {
                freed += size;
            }
        }
    }
    Ok(freed)
}

#[tauri::command]
pub fn pause(state: State<'_, AppState>) -> CmdResult<()> {
    state.player.pause();
    Ok(())
}

#[tauri::command]
pub fn resume(state: State<'_, AppState>) -> CmdResult<()> {
    state.player.resume();
    Ok(())
}

#[tauri::command(async)]
pub fn seek(state: State<'_, AppState>, position_ms: u64) -> CmdResult<i64> {
    // 返回引擎实际落点：在线流跳转可能失败，前端据此校准进度条，避免弹回时显示假位置。
    Ok(state.player.seek(position_ms))
}

#[tauri::command]
pub fn set_volume(state: State<'_, AppState>, volume: f32) -> CmdResult<()> {
    state.player.set_volume(volume);
    Ok(())
}

#[tauri::command]
pub fn set_muted(state: State<'_, AppState>, muted: bool) -> CmdResult<()> {
    state.player.set_muted(muted);
    Ok(())
}

#[tauri::command]
pub fn audio_devices() -> CmdResult<Vec<AudioDevice>> {
    Ok(audio::devices())
}

#[tauri::command]
pub fn set_audio_device(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.player.set_device(Some(id.clone()));

    let mut settings = settings_io::load(&state.settings_path);
    settings.output_device = Some(id);
    let _ = settings_io::save(&state.settings_path, &settings);
    Ok(())
}

/* ---------------- 设置与系统 ---------------- */

#[tauri::command]
pub fn load_settings(state: State<'_, AppState>) -> CmdResult<AppSettings> {
    Ok(settings_io::load(&state.settings_path))
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> CmdResult<()> {
    settings_io::save(&state.settings_path, &settings).map_err(err)?;
    state.player.set_volume(settings.volume as f32);
    Ok(())
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = mpsc::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    let picked = rx.recv().map_err(err)?;
    Ok(picked.map(|p| p.to_string()))
}

/// 桌面歌词窗口是 tauri.conf.json 里预先声明的（启动时隐藏）。
pub fn apply_desktop_lyrics(app: &AppHandle, open: bool) -> CmdResult<()> {
    let Some(window) = app.get_webview_window("lyrics-overlay") else {
        return Err("桌面歌词窗口不存在".into());
    };
    if open {
        // WebView2 默认会画一层不透明底色，透明窗口必须显式清掉。
        window
            .set_background_color(Some(Color(0, 0, 0, 0)))
            .map_err(err)?;
        // 重新 show 的窗口会丢掉 TOPMOST，这里每次显示都补一次。
        window.set_always_on_top(true).map_err(err)?;
        // 先 show 再取 outer_size：隐藏中的窗口在 Windows 上会返回过期尺寸，
        // 用它算居中会把歌词推到屏幕外。
        window.show().map_err(err)?;
        // 桌面歌词默认落在工作区底部居中，给任务栏歌词条留出空间。
        if let Some(monitor) = window.primary_monitor().map_err(err)? {
            let area = monitor.work_area();
            let size = window.outer_size().map_err(err)?;
            let x = area.position.x
                + ((area.size.width as i32 - size.width as i32) / 2).max(0);
            let y = area.position.y + area.size.height as i32 - size.height as i32 - 8;
            window
                .set_position(PhysicalPosition::new(x, y))
                .map_err(err)?;
        }
    } else {
        window.hide().map_err(err)?;
    }
    Ok(())
}

/// 任务栏歌词优先真正挂进 `Shell_TrayWnd`；挂载失败才退回“任务栏上方浮条”。
pub fn apply_taskbar_lyrics(app: &AppHandle, open: bool) -> CmdResult<()> {
    let Some(window) = app.get_webview_window("lyrics-taskbar") else {
        return Err("任务栏歌词窗口不存在".into());
    };
    if open {
        window
            .set_background_color(Some(Color(0, 0, 0, 0)))
            .map_err(err)?;
        window.set_ignore_cursor_events(true).map_err(err)?;

        #[cfg(target_os = "windows")]
        {
            // 必须在 Tauri show() 之前挂任务栏：先 show 会让 WebView2 变成
            // 不透明白底，再 SetParent 也救不回来。attach() 内部会 ShowWindow。
            if crate::taskbar_embed::attach(&window).is_ok() {
                return Ok(());
            }
        }

        // 非 Windows 或挂载失败：保持原来的工作区底部居中浮条。
        window.show().map_err(err)?;
        if let Some(monitor) = window.primary_monitor().map_err(err)? {
            let area = monitor.work_area();
            let size = window.outer_size().map_err(err)?;
            let x = area.position.x
                + ((area.size.width as i32 - size.width as i32) / 2).max(0);
            let y = area.position.y + area.size.height as i32 - size.height as i32 - 6;
            window
                .set_position(PhysicalPosition::new(x, y))
                .map_err(err)?;
        }
    } else {
        // 嵌入成任务栏子窗口后 hide() 不生效，先脱离 Shell_TrayWnd
        #[cfg(target_os = "windows")]
        crate::taskbar_embed::detach(&window);
        window.hide().map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_desktop_lyrics(app: AppHandle, open: bool) -> CmdResult<()> {
    apply_desktop_lyrics(&app, open)
}

#[tauri::command]
pub fn set_taskbar_lyrics(app: AppHandle, open: bool) -> CmdResult<()> {
    apply_taskbar_lyrics(&app, open)
}

/* ---------------- 游戏推荐页 ---------------- */

#[derive(serde::Deserialize)]
pub struct GameBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 游戏推荐页用独立子 WebView 直接加载官网首页。
/// 官网带 `X-Frame-Options: SAMEORIGIN`，普通 iframe 会被 WebView2 拒绝，
/// 而 Tauri 的子 WebView 不受这个响应头限制。
#[tauri::command]
pub async fn open_game_webview(app: AppHandle, bounds: GameBounds) -> CmdResult<()> {
    use tauri::webview::WebviewBuilder;
    use tauri::{LogicalPosition, LogicalSize, WebviewUrl};

    let window = app.get_window("main").ok_or("主窗口不存在")?;
    if let Some(view) = app.get_webview("game-home") {
        view.set_position(LogicalPosition::new(bounds.x, bounds.y))
            .map_err(err)?;
        view.set_size(LogicalSize::new(
            bounds.width.max(1.0),
            bounds.height.max(1.0),
        ))
        .map_err(err)?;
        view.show().map_err(err)?;
        return Ok(());
    }

    let url = WebviewUrl::External(
        "https://dianwanyouxi.online/"
            .parse()
            .map_err(|_| "游戏推荐地址解析失败".to_string())?,
    );
    window
        .add_child(
            WebviewBuilder::new("game-home", url)
                .background_color(Color(255, 255, 255, 255)),
            LogicalPosition::new(bounds.x, bounds.y),
            LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)),
        )
        .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn resize_game_webview(app: AppHandle, bounds: GameBounds) -> CmdResult<()> {
    use tauri::{LogicalPosition, LogicalSize};

    let Some(view) = app.get_webview("game-home") else {
        return Ok(());
    };
    view.set_position(LogicalPosition::new(bounds.x, bounds.y))
        .map_err(err)?;
    view.set_size(LogicalSize::new(
        bounds.width.max(1.0),
        bounds.height.max(1.0),
    ))
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn close_game_webview(app: AppHandle) {
    if let Some(view) = app.get_webview("game-home") {
        let _ = view.close();
    }
}
