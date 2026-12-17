use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use audigo_core::audio::{self, Player};
use audigo_core::db::Db;
use audigo_core::model::PositionTick;
use audigo_core::util::now_ms;

pub struct AppState {
    pub db: Mutex<Db>,
    pub player: Player,
    pub settings_path: PathBuf,
    pub kugou: crate::kugou::KugouSlot,
}

pub fn init(app: AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;

    let db = Db::open(&dir.join("library.db"))?;
    let settings_path = dir.join("settings.json");
    let settings = audigo_core::settings::load(&settings_path);

    let (tx, rx) = mpsc::channel();
    let player = audio::spawn(tx);
    player.set_volume(settings.volume as f32);
    if settings.output_device.is_some() {
        player.set_device(settings.output_device.clone());
    }

    app.manage(AppState {
        db: Mutex::new(db),
        player,
        settings_path,
        kugou: crate::kugou::KugouSlot(Mutex::new(crate::kugou::KugouStore::load(&dir))),
    });

    // 引擎事件：整曲结束 / 解码失败时立刻同步一次状态，
    // UI 的「播完自动下一首」依赖这次即时推送，不能只等心跳。
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                let snapshot = handle.state::<AppState>().player.snapshot();
                let _ = handle.emit("player://state", &snapshot);
            }
        });
    }

    // 200ms 心跳：state 只在内容变化时推送，position 每次都推（前端做插值锚点）
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            let mut last = String::new();
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let snapshot = handle.state::<AppState>().player.snapshot();
                let encoded = serde_json::to_string(&snapshot).unwrap_or_default();
                if encoded != last {
                    last = encoded;
                    let _ = handle.emit("player://state", &snapshot);
                }
                let tick = PositionTick {
                    position_ms: snapshot.position_ms,
                    at: now_ms(),
                };
                let _ = handle.emit("player://position", &tick);
            }
        });
    }

    Ok(())
}
