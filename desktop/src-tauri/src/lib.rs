// Tauri 命令的参数由前端契约固定，拆成结构体的收益有限。
#![allow(clippy::too_many_arguments)]

mod catalog;
mod commands;
mod downloads;
mod extra;
mod history;
mod kugou;
mod state;
mod taskbar_embed;

/// 诊断用：返回已成功注册的媒体键。系统里被别的播放器占用时这里会缺项。
#[tauri::command]
fn media_keys_status(app: tauri::AppHandle) -> Vec<String> {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut};
    let gs = app.global_shortcut();
    [
        ("playpause", Code::MediaPlayPause),
        ("next", Code::MediaTrackNext),
        ("prev", Code::MediaTrackPrevious),
        ("stop", Code::MediaStop),
    ]
    .into_iter()
    .filter(|(_, code)| gs.is_registered(Shortcut::new(None, *code)))
    .map(|(name, _)| name.to_string())
    .collect()
}

/// 用系统默认程序打开 URL（MV 直链交给外部播放器）。
#[tauri::command]
fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

/// 在资源管理器里定位下载文件。
#[tauri::command]
fn reveal_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

/// 从托盘恢复主窗口：隐藏过的窗口只 show 不会自动聚焦，所以补 unminimize + focus。
fn show_main_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn run() {
    use tauri::{
        menu::MenuBuilder,
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
        Emitter, Manager, WindowEvent,
    };
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let action = match shortcut.key {
                        Code::MediaTrackNext => "next",
                        Code::MediaTrackPrevious => "prev",
                        Code::MediaStop => "stop",
                        _ => "toggle",
                    };
                    let _ = app.emit("media://action", action);
                })
                .build(),
        )
        .setup(|app| {
            state::init(app.handle().clone())?;

            // 托盘菜单：播放控制只发事件，真正的播放器状态仍由前端持有。
            let menu = MenuBuilder::new(app)
                .text("show", "显示主窗口")
                .separator()
                .text("toggle", "播放 / 暂停")
                .text("prev", "上一首")
                .text("next", "下一首")
                .separator()
                .text("lyrics", "显示 / 隐藏桌面歌词")
                .text("taskbar-lyrics", "显示 / 隐藏任务栏歌词")
                .separator()
                .text("quit", "退出 AudiGo")
                .build()?;

            let mut tray_builder = TrayIconBuilder::with_id("audigo-tray")
                .tooltip("AudiGo")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    action @ ("toggle" | "prev" | "next" | "lyrics" | "taskbar-lyrics") => {
                        let _ = app.emit("tray://action", action);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => show_main_window(tray.app_handle()),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let tray = tray_builder.build(app)?;
            // TrayIcon 是引用计数句柄，必须托管起来，否则 setup 结束就会被回收。
            let _ = app.manage(tray);

            let app_state = app.state::<state::AppState>();
            let settings = audigo_core::settings::load(&app_state.settings_path);
            if settings.show_desktop_lyrics {
                let _ = commands::apply_desktop_lyrics(app.handle(), true);
            }
            if settings.show_taskbar_lyrics {
                let _ = commands::apply_taskbar_lyrics(app.handle(), true);
            }
            if settings.start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            } else {
                show_main_window(app.handle());
            }

            // 媒体键尽力而为：被系统或其他播放器占用时注册失败，不影响启动。
            let gs = app.global_shortcut();
            for code in [
                Code::MediaPlayPause,
                Code::MediaTrackNext,
                Code::MediaTrackPrevious,
                Code::MediaStop,
            ] {
                let _ = gs.register(Shortcut::new(None, code));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            api.prevent_close();

            let app = window.app_handle().clone();
            let settings = {
                let app_state = app.state::<state::AppState>();
                audigo_core::settings::load(&app_state.settings_path)
            };
            match settings.close_action.as_str() {
                "exit" => app.exit(0),
                "minimize" => {
                    let _ = window.hide();
                }
                _ => {
                    let win = window.clone();
                    let exit_app = app.clone();
                    app.dialog()
                        .message("关闭窗口时最小化到系统托盘，还是直接退出？")
                        .title("AudiGo")
                        .buttons(MessageDialogButtons::YesNoCancelCustom(
                            "最小化到托盘".into(),
                            "直接退出".into(),
                            "取消".into(),
                        ))
                        .show_with_result(move |result| match result {
                            MessageDialogResult::Yes => {
                                let _ = win.hide();
                            }
                            MessageDialogResult::Custom(label) if label == "最小化到托盘" => {
                                let _ = win.hide();
                            }
                            MessageDialogResult::No => {
                                exit_app.exit(0);
                            }
                            MessageDialogResult::Custom(label) if label == "直接退出" => {
                                exit_app.exit(0);
                            }
                            _ => {}
                        });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            media_keys_status,
            open_external,
            reveal_file,
            commands::scan_library,
            commands::page_tracks,
            commands::search_local,
            commands::track_lyrics,
            commands::player_state,
            commands::play,
            commands::pause,
            commands::resume,
            commands::seek,
            commands::set_volume,
            commands::set_muted,
            commands::audio_devices,
            commands::set_audio_device,
            commands::load_settings,
            commands::save_settings,
            commands::pick_folder,
            commands::set_desktop_lyrics,
            commands::set_taskbar_lyrics,
            commands::open_game_webview,
            commands::resize_game_webview,
            commands::close_game_webview,
            commands::play_url,
            commands::cache_info,
            commands::clear_cache,
            history::record_play,
            history::recent_tracks,
            history::clear_history,
            kugou::kugou_session,
            kugou::kugou_qr,
            kugou::kugou_qr_check,
            kugou::kugou_send_captcha,
            kugou::kugou_login_cellphone,
            kugou::kugou_logout,
            kugou::kugou_search,
            kugou::kugou_song_url,
            kugou::kugou_claim_vip,
            kugou::kugou_ensure_vip,
            kugou::kugou_lyric,
            kugou::kugou_ranks,
            kugou::kugou_rank_songs,
            kugou::kugou_favorites,
            kugou::kugou_favorite_hashes,
            kugou::kugou_favorite_add,
            kugou::kugou_favorite_remove,
            kugou::kugou_playlists,
            kugou::kugou_playlist_songs,
            kugou::kugou_playlist_add,
            kugou::kugou_playlist_create,
            kugou::kugou_playlist_rename,
            kugou::kugou_playlist_delete,
            kugou::kugou_playlist_remove,
            catalog::kugou_daily,
            catalog::kugou_fm,
            catalog::kugou_ai_recommend,
            catalog::kugou_new_songs,
            catalog::kugou_new_albums,
            catalog::kugou_album,
            catalog::kugou_album_songs,
            catalog::kugou_artist,
            catalog::kugou_artist_songs,
            catalog::kugou_public_playlist,
            catalog::kugou_public_playlist_songs,
            catalog::kugou_search_artists,
            catalog::kugou_search_albums,
            catalog::kugou_search_playlists,
            catalog::kugou_search_mvs,
            catalog::kugou_hot_search,
            catalog::kugou_search_suggest,
            catalog::kugou_mv_url,
            catalog::kugou_mv_cache,
            extra::kugou_cloud_history,
            extra::kugou_continue_playing,
            extra::kugou_listen_rank,
            extra::kugou_listen_total,
            extra::kugou_followed_artists,
            extra::kugou_followed_newsongs,
            extra::kugou_artist_followed,
            extra::kugou_set_artist_follow,
            extra::kugou_purchased_songs,
            extra::kugou_purchased_albums,
            extra::kugou_artist_albums,
            extra::kugou_artist_mvs,
            extra::kugou_artists,
            extra::kugou_playlist_tags,
            extra::kugou_discover_playlists,
            extra::kugou_similar_playlists,
            extra::kugou_theme_playlists,
            extra::kugou_effect_playlists,
            extra::kugou_daily_playlist,
            extra::kugou_song_climax,
            extra::kugou_song_versions,
            extra::kugou_song_quality,
            extra::kugou_mv_detail,
            downloads::kugou_download,
            downloads::downloads_list,
            downloads::download_delete,
            downloads::download_path,
            downloads::downloads_dir,
            downloads::open_downloads_dir,
            downloads::downloads_clear,
        ])
        .run(tauri::generate_context!())
        .expect("AudiGo 启动失败");
}
