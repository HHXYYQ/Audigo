//! 账号云数据、歌手扩展、歌单发现、歌曲详情的 Tauri 命令。

use serde::Serialize;
use tauri::State;

use crate::catalog::{
    albums_page, artists_page, mvs_page, playlists_page, register, songs_page, AlbumPageDto,
    ArtistPageDto, MvPageDto, PlaylistPageDto, SongPageDto,
};
use crate::kugou::cover_url;
use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

fn snapshot(state: &State<'_, AppState>) -> CmdResult<source_kugou::State> {
    let g = state.kugou.0.lock().map_err(err)?;
    Ok(g.state.clone())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTagDto {
    tag_id: String,
    name: String,
    count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenTotalDto {
    listen_total: i64,
    covers: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyPlaylistDto {
    name: String,
    cover_url: String,
    total: u32,
    songs: Vec<crate::kugou::OnlineSong>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClimaxDto {
    start_ms: i64,
    end_ms: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityOptionDto {
    quality: String,
    label: String,
    exists: bool,
    need_vip: bool,
    obtainable: bool,
    free_listen: bool,
    bitrate: i64,
    size_text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityDetailDto {
    free_song: bool,
    best_free_quality: String,
    options: Vec<QualityOptionDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MvDetailDto {
    mv_id: String,
    name: String,
    artist: String,
    cover_url: String,
    description: String,
    publish_time: String,
    play_count: i64,
    duration_sec: u32,
}

#[tauri::command]
pub async fn kugou_cloud_history(
    state: State<'_, AppState>,
    limit: u32,
) -> CmdResult<Vec<crate::kugou::OnlineSong>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client.cloud_history(limit).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_continue_playing(
    state: State<'_, AppState>,
    limit: u32,
) -> CmdResult<Vec<crate::kugou::OnlineSong>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client.continue_playing(limit).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_listen_rank(
    state: State<'_, AppState>,
    list_type: u32,
) -> CmdResult<Vec<crate::kugou::OnlineSong>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client.listen_rank(list_type).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_listen_total(state: State<'_, AppState>) -> CmdResult<ListenTotalDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let total = client.listen_total().await.map_err(err)?;
    Ok(ListenTotalDto {
        listen_total: total.listen_total,
        covers: total.covers.into_iter().map(|c| cover_url(&c)).collect(),
    })
}

#[tauri::command]
pub async fn kugou_followed_artists(
    state: State<'_, AppState>,
) -> CmdResult<ArtistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.followed_artists().await.map_err(err)?;
    Ok(artists_page(items))
}

#[tauri::command]
pub async fn kugou_followed_newsongs(
    state: State<'_, AppState>,
    limit: u32,
) -> CmdResult<Vec<crate::kugou::OnlineSong>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client.followed_newsongs(limit).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_artist_followed(
    state: State<'_, AppState>,
    author_id: String,
) -> CmdResult<bool> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.followed_artists().await.map_err(err)?;
    Ok(items.iter().any(|a| a.author_id == author_id))
}

#[tauri::command]
pub async fn kugou_set_artist_follow(
    state: State<'_, AppState>,
    author_id: String,
    follow: bool,
) -> CmdResult<bool> {
    let client = snapshot(&state)?.client().map_err(err)?;
    if follow {
        client.follow_artist(&author_id).await.map_err(err)?;
    } else {
        client.unfollow_artist(&author_id).await.map_err(err)?;
    }
    Ok(follow)
}

#[tauri::command]
pub async fn kugou_purchased_songs(
    state: State<'_, AppState>,
    page: u32,
    limit: u32,
) -> CmdResult<Vec<crate::kugou::OnlineSong>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client.purchased_songs(page, limit).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(register(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_purchased_albums(
    state: State<'_, AppState>,
    page: u32,
    limit: u32,
) -> CmdResult<AlbumPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.purchased_albums(page, limit).await.map_err(err)?;
    Ok(albums_page(items))
}

#[tauri::command]
pub async fn kugou_artist_albums(
    state: State<'_, AppState>,
    author_id: String,
    page: u32,
    limit: u32,
    sort: String,
) -> CmdResult<AlbumPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client
        .artist_albums(&author_id, page.max(1), limit.clamp(1, 50), &sort)
        .await
        .map_err(err)?;
    Ok(albums_page(items))
}

#[tauri::command]
pub async fn kugou_artist_mvs(
    state: State<'_, AppState>,
    author_id: String,
    page: u32,
    limit: u32,
) -> CmdResult<MvPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client
        .artist_videos(&author_id, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    Ok(mvs_page(items))
}

#[tauri::command]
pub async fn kugou_artists(
    state: State<'_, AppState>,
    region: u32,
    sex: u32,
) -> CmdResult<ArtistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.artist_list(region, sex).await.map_err(err)?;
    Ok(artists_page(items))
}

#[tauri::command]
pub async fn kugou_playlist_tags(state: State<'_, AppState>) -> CmdResult<Vec<PlaylistTagDto>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let tags = client.playlist_tags().await.map_err(err)?;
    Ok(tags
        .into_iter()
        .map(|t| PlaylistTagDto {
            tag_id: t.tag_id,
            name: t.name,
            count: t.count,
        })
        .collect())
}

#[tauri::command]
pub async fn kugou_discover_playlists(
    state: State<'_, AppState>,
    category_id: i64,
    page: u32,
    limit: u32,
) -> CmdResult<PlaylistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client
        .discover_playlists(category_id, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    Ok(playlists_page(items))
}

#[tauri::command]
pub async fn kugou_similar_playlists(
    state: State<'_, AppState>,
    gid: String,
) -> CmdResult<PlaylistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.similar_playlists(&gid).await.map_err(err)?;
    Ok(playlists_page(items))
}

#[tauri::command]
pub async fn kugou_theme_playlists(
    state: State<'_, AppState>,
) -> CmdResult<PlaylistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client.theme_playlists().await.map_err(err)?;
    Ok(playlists_page(items))
}

#[tauri::command]
pub async fn kugou_effect_playlists(
    state: State<'_, AppState>,
    page: u32,
    limit: u32,
) -> CmdResult<PlaylistPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let items = client
        .effect_playlists(page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    Ok(playlists_page(items))
}

#[tauri::command]
pub async fn kugou_daily_playlist(state: State<'_, AppState>) -> CmdResult<DailyPlaylistDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let daily = client.daily_playlist().await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(DailyPlaylistDto {
        name: daily.name,
        cover_url: cover_url(&daily.cover),
        total: daily.total,
        songs: register(&mut g.catalog, daily.songs),
    })
}

#[tauri::command]
pub async fn kugou_song_climax(
    state: State<'_, AppState>,
    hash: String,
) -> CmdResult<Option<ClimaxDto>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let climax = client.song_climax(&hash).await.map_err(err)?;
    Ok(climax.map(|c| ClimaxDto {
        start_ms: c.start_ms,
        end_ms: c.end_ms,
    }))
}

#[tauri::command]
pub async fn kugou_song_versions(
    state: State<'_, AppState>,
    album_audio_id: String,
    page: u32,
    limit: u32,
) -> CmdResult<SongPageDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let songs = client
        .song_versions(&album_audio_id, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    Ok(songs_page(&mut g.catalog, songs))
}

#[tauri::command]
pub async fn kugou_song_quality(
    state: State<'_, AppState>,
    hash: String,
) -> CmdResult<QualityDetailDto> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let detail = client.quality_detail(&hash).await.map_err(err)?;
    Ok(QualityDetailDto {
        free_song: detail.free_song,
        best_free_quality: detail.best_free_quality,
        options: detail
            .options
            .into_iter()
            .map(|o| QualityOptionDto {
                quality: o.quality,
                label: o.label,
                exists: o.exists,
                need_vip: o.need_vip,
                obtainable: o.obtainable,
                free_listen: o.free_listen,
                bitrate: o.bitrate,
                size_text: o.size_text,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn kugou_mv_detail(
    state: State<'_, AppState>,
    mv_id: String,
) -> CmdResult<Option<MvDetailDto>> {
    let client = snapshot(&state)?.client().map_err(err)?;
    let detail = client.mv_detail(&mv_id).await.map_err(err)?;
    Ok(detail.map(|d| MvDetailDto {
        mv_id: d.mv_id,
        name: d.name,
        artist: d.artist,
        cover_url: cover_url(&d.cover),
        description: d.description,
        publish_time: d.publish_time,
        play_count: d.play_count,
        duration_sec: d.duration_sec,
    }))
}
