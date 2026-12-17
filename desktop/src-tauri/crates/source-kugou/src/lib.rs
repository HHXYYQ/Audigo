//! AudiGo 的酷狗概念版音源。
//!
//! 覆盖：设备注册（dfid）、扫码登录、播放地址（默认最高音质优先）、歌词、搜索、
//! 每日畅听 VIP 领取。
//!
//! ```no_run
//! # async fn demo() -> source_kugou::Result<()> {
//! use source_kugou::{Quality, State};
//! let state = State::load_or_create(std::path::Path::new("kugou.json"));
//! let mut client = state.client()?;
//! if !client.has_device_id() {
//!     client.register_device().await?;
//! }
//! let song = client.search("发如雪", 1, 5).await?.remove(0);
//! let play = client
//!     .best_play_url(&song.hash, &song.album_audio_id)
//!     .await?;
//! assert!(play.map(|p| p.quality == Quality::Flac).unwrap_or(false));
//! # Ok(())
//! # }
//! ```

// 上游接口的入参列表和参数表构建方式由契约决定；机械改写这些 lint 反而降低可读性。
#![allow(
    clippy::collapsible_if,
    clippy::too_many_arguments,
    clippy::vec_init_then_push
)]

/// 诊断日志：默认静默，设置 AUDIGO_DEBUG=1 才输出（本 crate 不依赖 audigo-core）。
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

pub mod api;
pub mod api_catalog;
pub mod api_extra;
pub mod api_login;
pub mod config;
pub mod crypto;
pub mod device;
pub mod error;
pub mod http;
pub mod sign;
pub mod state;

pub use api::{
    ListSong, ListSongs, PlayUrl, QrState, Quality, Rank, RankSongs, SearchSong, UserList, VipClaim,
};
pub use api_catalog::{
    Album, AlbumPage, Artist, ArtistPage, Mv, MvPage, PlaylistPage, PublicPlaylist, SongPage,
};
pub use api_extra::{
    Climax, DailyPlaylist, ListenTotal, MvDetail, PlaylistTag, QualityDetail, QualityOption,
};
pub use api_login::{CellphoneAccount, CellphoneLogin};
pub use device::{Auth, Device};
pub use error::{Error, Result};
pub use http::Client;
pub use state::State;
