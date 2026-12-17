//! AudiGo 播放内核。
//!
//! 纪律：本 crate 不允许出现 `use tauri::*`，也不允许依赖任何 UI 框架。
//! 所有能力以普通 Rust API 暴露，由上层（src-tauri）包装成 IPC 命令。

/// 诊断日志：默认静默，设置 AUDIGO_DEBUG=1 才输出到终端。
/// 避免 release 版把上游响应等调试信息写进用户日志。
#[macro_export]
macro_rules! debugln {
    ($($arg:tt)*) => {
        if std::env::var("AUDIGO_DEBUG")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
        {
            eprintln!($($arg)*);
        }
    };
}

pub mod audio;
pub mod db;
pub mod error;
pub mod http_source;
pub mod lyrics;
pub mod model;
pub mod scan;
pub mod settings;
pub mod tags;
pub mod util;

pub use error::{CoreError, Result};
