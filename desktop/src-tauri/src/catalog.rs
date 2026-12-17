//! 推荐、分类搜索、专辑 / 歌手 / 公开歌单 / MV 的 Tauri 命令。
//!
//! 命令层只做两件事：把音源 DTO 翻成前端 DTO（封面补全、在线曲目登记），
//! 以及把 `OnlineMeta` 写进本次会话的 catalog。

use serde::Serialize;
use tauri::State;

use crate::kugou::{cover_url, push_song, Catalog, OnlineSong};
use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongPageDto {
    total: u32,
    songs: Vec<OnlineSong>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDto {
    album_id: String,
    name: String,
    artist: String,
    cover_url: String,
    publish_date: String,
    song_count: u32,
    intro: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumPageDto {
    total: u32,
    items: Vec<AlbumDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDto {
    author_id: String,
    name: String,
    avatar_url: String,
    fans: i64,
    song_count: u32,
    album_count: u32,
    intro: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPageDto {
    total: u32,
    items: Vec<ArtistDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    global_collection_id: String,
    name: String,
    cover_url: String,
    creator: String,
    count: u32,
    play_count: i64,
    intro: String,
    tags: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistPageDto {
    total: u32,
    items: Vec<PlaylistDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MvDto {
    mv_id: String,
    name: String,
    artist: String,
    mv_hash: String,
    cover_url: String,
    duration_sec: u32,
    audio_hash: String,
    album_audio_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MvPageDto {
    total: u32,
    items: Vec<MvDto>,
}

pub(crate) fn album(src: source_kugou::Album) -> AlbumDto {
    AlbumDto {
        album_id: src.album_id,
        name: src.name,
        artist: src.artist,
        cover_url: cover_url(&src.cover),
        publish_date: src.publish_date,
        song_count: src.song_count,
        intro: src.intro,
    }
}

pub(crate) fn artist(src: source_kugou::Artist) -> ArtistDto {
    ArtistDto {
        author_id: src.author_id,
        name: src.name,
        avatar_url: cover_url(&src.avatar),
        fans: src.fans,
        song_count: src.song_count,
        album_count: src.album_count,
        intro: src.intro,
    }
}

pub(crate) fn playlist(src: source_kugou::PublicPlaylist) -> PlaylistDto {
    PlaylistDto {
        global_collection_id: src.global_collection_id,
        name: src.name,
        cover_url: cover_url(&src.cover),
        creator: src.creator,
        count: src.count,
        play_count: src.play_count,
        intro: src.intro,
        tags: src.tags,
    }
}

pub(crate) fn mv(src: source_kugou::Mv) -> MvDto {
    MvDto {
        mv_id: src.mv_id,
        name: src.name,
        artist: src.artist,
        mv_hash: src.mv_hash,
        cover_url: cover_url(&src.cover),
        duration_sec: src.duration_sec,
        audio_hash: src.audio_hash,
        album_audio_id: src.album_audio_id,
    }
}

/// 把一批在线歌曲登记进 catalog，并翻成前端 DTO。
pub(crate) fn register(
    catalog: &mut Catalog,
    songs: Vec<source_kugou::SearchSong>,
) -> Vec<OnlineSong> {
    let mut out = Vec::with_capacity(songs.len());
    for song in songs {
        push_song(catalog, &mut out, song);
    }
    out
}

pub(crate) fn song_page(catalog: &mut Catalog, page: source_kugou::SongPage) -> SongPageDto {
    SongPageDto {
        total: page.total,
        songs: register(catalog, page.songs),
    }
}

/// 命令层已经拿到歌曲、只需要补 catalog 时用这个。
pub(crate) fn songs_page(
    catalog: &mut Catalog,
    songs: Vec<source_kugou::SearchSong>,
) -> SongPageDto {
    SongPageDto {
        total: songs.len() as u32,
        songs: register(catalog, songs),
    }
}

pub(crate) fn albums_page(items: Vec<source_kugou::Album>) -> AlbumPageDto {
    AlbumPageDto {
        total: items.len() as u32,
        items: items.into_iter().map(album).collect(),
    }
}

pub(crate) fn artists_page(items: Vec<source_kugou::Artist>) -> ArtistPageDto {
    ArtistPageDto {
        total: items.len() as u32,
        items: items.into_iter().map(artist).collect(),
    }
}

pub(crate) fn playlists_page(items: Vec<source_kugou::PublicPlaylist>) -> PlaylistPageDto {
    PlaylistPageDto {
        total: items.len() as u32,
        items: items.into_iter().map(playlist).collect(),
    }
}

pub(crate) fn mvs_page(items: Vec<source_kugou::Mv>) -> MvPageDto {
    MvPageDto {
        total: items.len() as u32,
        items: items.into_iter().map(mv).collect(),
    }
}

/// 在线歌曲转本地可播放的 `OnlineSong`（供下载页、详情页的播放全部）。
#[tauri::command]
pub async fn kugou_daily(state: State<'_, AppState>) -> CmdResult<Vec<OnlineSong>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let songs = client.daily_recommend().await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_fm(state: State<'_, AppState>) -> CmdResult<Vec<OnlineSong>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let songs = client.personal_fm().await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_ai_recommend(state: State<'_, AppState>) -> CmdResult<Vec<OnlineSong>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let songs = client.ai_recommend().await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

/// `rank_id`：0 全部 / 21608 华语 / 28 欧美 / 24045 韩国 / 24047 日本。
#[tauri::command]
pub async fn kugou_new_songs(
    state: State<'_, AppState>,
    rank_id: i32,
    page: u32,
    limit: u32,
) -> CmdResult<SongPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page = client
        .new_songs(rank_id, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(song_page(&mut g.catalog, page))
}

#[tauri::command]
pub async fn kugou_new_albums(
    state: State<'_, AppState>,
    page: u32,
    limit: u32,
) -> CmdResult<AlbumPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page = client
        .new_albums(page.max(1), limit.clamp(1, 30))
        .await
        .map_err(err)?;
    Ok(AlbumPageDto {
        total: page.total,
        items: page.items.into_iter().map(album).collect(),
    })
}

#[tauri::command]
pub async fn kugou_album(state: State<'_, AppState>, album_id: String) -> CmdResult<AlbumDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let detail = client.album_detail(&album_id).await.map_err(err)?;
    Ok(album(detail))
}

#[tauri::command]
pub async fn kugou_album_songs(
    state: State<'_, AppState>,
    album_id: String,
    page: u32,
    limit: u32,
) -> CmdResult<SongPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page = client
        // 这个接口 pagesize 超过 50 会直接返回空 data，不是报错，必须夹住
        .album_songs(&album_id, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(song_page(&mut g.catalog, page))
}

#[tauri::command]
pub async fn kugou_artist(state: State<'_, AppState>, author_id: String) -> CmdResult<ArtistDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let detail = client.artist_detail(&author_id).await.map_err(err)?;
    Ok(artist(detail))
}

#[tauri::command]
pub async fn kugou_artist_songs(
    state: State<'_, AppState>,
    author_id: String,
    page: u32,
    limit: u32,
    sort: String,
) -> CmdResult<SongPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page = client
        .artist_songs(&author_id, page.max(1), limit.clamp(1, 50), &sort)
        .await
        .map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(song_page(&mut g.catalog, page))
}

#[tauri::command]
pub async fn kugou_public_playlist(
    state: State<'_, AppState>,
    gid: String,
) -> CmdResult<PlaylistDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let detail = client.public_playlist_detail(&gid).await.map_err(err)?;
    Ok(playlist(detail))
}

#[tauri::command]
pub async fn kugou_public_playlist_songs(
    state: State<'_, AppState>,
    gid: String,
    page: u32,
    limit: u32,
) -> CmdResult<SongPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page = client
        .public_playlist_songs(&gid, page.max(1), limit.clamp(1, 100))
        .await
        .map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(song_page(&mut g.catalog, page))
}

#[tauri::command]
pub async fn kugou_search_artists(
    state: State<'_, AppState>,
    keyword: String,
    page: u32,
    limit: u32,
) -> CmdResult<ArtistPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let data = client
        .search_artists(keyword.trim(), page.max(1), limit.clamp(1, 30))
        .await
        .map_err(err)?;
    Ok(ArtistPageDto {
        total: data.total,
        items: data.items.into_iter().map(artist).collect(),
    })
}

#[tauri::command]
pub async fn kugou_search_albums(
    state: State<'_, AppState>,
    keyword: String,
    page: u32,
    limit: u32,
) -> CmdResult<AlbumPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let data = client
        .search_albums(keyword.trim(), page.max(1), limit.clamp(1, 30))
        .await
        .map_err(err)?;
    Ok(AlbumPageDto {
        total: data.total,
        items: data.items.into_iter().map(album).collect(),
    })
}

#[tauri::command]
pub async fn kugou_search_playlists(
    state: State<'_, AppState>,
    keyword: String,
    page: u32,
    limit: u32,
) -> CmdResult<PlaylistPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let data = client
        .search_playlists(keyword.trim(), page.max(1), limit.clamp(1, 30))
        .await
        .map_err(err)?;
    Ok(PlaylistPageDto {
        total: data.total,
        items: data.items.into_iter().map(playlist).collect(),
    })
}

#[tauri::command]
pub async fn kugou_search_mvs(
    state: State<'_, AppState>,
    keyword: String,
    page: u32,
    limit: u32,
) -> CmdResult<MvPageDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let data = client
        .search_mvs(keyword.trim(), page.max(1), limit.clamp(1, 30))
        .await
        .map_err(err)?;
    Ok(MvPageDto {
        total: data.total,
        items: data.items.into_iter().map(mv).collect(),
    })
}

#[tauri::command]
pub async fn kugou_hot_search(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    client.hot_search().await.map_err(err)
}

#[tauri::command]
pub async fn kugou_search_suggest(
    state: State<'_, AppState>,
    keyword: String,
) -> CmdResult<Vec<String>> {
    if keyword.trim().is_empty() {
        return Ok(Vec::new());
    }
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    client.search_suggest(keyword.trim()).await.map_err(err)
}

#[tauri::command]
pub async fn kugou_mv_url(
    state: State<'_, AppState>,
    mv_hash: String,
) -> CmdResult<Option<String>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    // 原样返回 http：酷狗 CDN 的 https 证书链在不少网络下是坏的，
    // 真正播放走本地缓存，这个地址只用于复制/排查。
    client.mv_url(&mv_hash).await.map_err(err)
}

/// 把 MV 缓存到本地再用 asset 协议播放。
/// WebView2 会以「URL safety check」拒绝直接加载远程视频，本地文件不受影响。
#[tauri::command]
pub async fn kugou_mv_cache(state: State<'_, AppState>, mv_hash: String) -> CmdResult<String> {
    let dir = state
        .settings_path
        .parent()
        .ok_or("找不到应用数据目录")?
        .join("mv-cache");
    std::fs::create_dir_all(&dir).map_err(err)?;

    let hash = mv_hash.to_lowercase();
    if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("MV hash 不合法".into());
    }
    let existing = dir.join(format!("{hash}.mkv"));
    if existing.exists() && std::fs::metadata(&existing).map(|m| m.len()).unwrap_or(0) > 1024 {
        return Ok(existing.to_string_lossy().to_string());
    }

    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let url = client
        .mv_url(&mv_hash)
        .await
        .map_err(err)?
        .ok_or_else(|| "没有拿到 MV 地址".to_string())?;

    let resp = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .map_err(err)?
        .get(&url)
        .send()
        .await
        .map_err(err)?;
    if !resp.status().is_success() {
        return Err(format!("MV 下载失败：HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(err)?;
    if bytes.len() < 1024 {
        return Err("MV 下载结果异常（文件过小）".into());
    }

    let part = dir.join(format!("{hash}.mkv.part"));
    std::fs::write(&part, &bytes).map_err(err)?;
    std::fs::rename(&part, &existing).map_err(err)?;
    Ok(existing.to_string_lossy().to_string())
}
