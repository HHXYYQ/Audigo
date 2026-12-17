//! 账号云数据、歌手扩展、歌单发现和播放器详情接口。
//!
//! 这一层的上游返回结构在不同版本之间并不完全一致，因此统一用「递归找歌 /
//! 递归找歌单」的宽松解析，避免某个字段改名就把整页打空。

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::SearchSong;
use crate::config::{APPID, CLIENTVER, GATEWAY};
use crate::crypto::{aes256_hex, random_lower_alnum, rsa_pkcs1_hex, rsa_raw_hex_right_pad};
use crate::device::{merge, now_secs, Params};
use crate::error::{api_err, Result};
use crate::http::{Client, Signing};
use crate::sign::{md5_hex, sign_params_key};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistTag {
    pub tag_id: String,
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Climax {
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QualityOption {
    pub quality: String,
    pub label: String,
    pub exists: bool,
    pub need_vip: bool,
    pub obtainable: bool,
    pub free_listen: bool,
    pub bitrate: i64,
    pub size_text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QualityDetail {
    pub free_song: bool,
    pub best_free_quality: String,
    pub options: Vec<QualityOption>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ListenTotal {
    pub listen_total: i64,
    pub covers: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyPlaylist {
    pub name: String,
    pub cover: String,
    pub total: u32,
    pub songs: Vec<SearchSong>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MvDetail {
    pub mv_id: String,
    pub name: String,
    pub artist: String,
    pub cover: String,
    pub description: String,
    pub publish_time: String,
    pub play_count: i64,
    pub duration_sec: u32,
}

/* ---------------- 宽松解析 ---------------- */

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn n(v: &Value, k: &str) -> i64 {
    v.get(k)
        .and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0)
}

fn first_s(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        let value = s(v, k);
        if !value.is_empty() && value != "0" && value != "null" {
            return value;
        }
    }
    String::new()
}

fn id_text(v: &Value, k: &str) -> String {
    v.get(k)
        .map(|x| match x {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn id_first(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        let value = id_text(v, k);
        if !value.is_empty() && value != "0" {
            return value;
        }
    }
    String::new()
}

fn nested<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&Value::Null)
}

fn title_from_name(raw: &str) -> String {
    let mut text = raw.trim().to_string();
    for ext in [".mp3", ".flac", ".m4a", ".wav", ".ogg"] {
        if text.to_ascii_lowercase().ends_with(ext) {
            text.truncate(text.len() - ext.len());
            break;
        }
    }
    text.split(" - ").nth(1).unwrap_or(&text).trim().to_string()
}

fn parse_loose_song(v: &Value) -> Option<SearchSong> {
    // 「更多版本」接口把歌曲拆在 base / audio_info / album_info / authors 四处。
    if let (Some(base), Some(audio)) = (v.get("base"), v.get("audio_info")) {
        let title = first_s(base, &["songname", "audio_name", "name"]);
        let hash = first_s(audio, &["hash_flac", "hash_320", "hash_high", "hash"]);
        if !title.is_empty() && !hash.is_empty() {
            let album_info = nested(v, "album_info");
            let copyright = nested(v, "copyright");
            let duration = n(audio, "timelength");
            let artist = first_s(base, &["author_name"]);
            let artist_id = v
                .get("authors")
                .and_then(|x| x.as_array())
                .and_then(|a| a.first())
                .and_then(|a| a.get("base"))
                .map(|b| id_first(b, &["author_id"]))
                .unwrap_or_default();
            return Some(SearchSong {
                title,
                artist,
                artist_id,
                album: first_s(base, &["album_name"]),
                album_id: id_first(base, &["album_id"]),
                hash,
                album_audio_id: id_first(base, &["album_audio_id", "audio_id"]),
                duration_sec: if duration > 1000 {
                    (duration / 1000) as u32
                } else {
                    duration as u32
                },
                pay_type: n(copyright, "pay_type"),
                privilege: n(copyright, "privilege"),
                heat: n(v, "heat"),
                cover: first_s(album_info, &["cover"]),
            });
        }
    }

    let hash = first_s(v, &["hash", "hash_128", "320hash", "sqhash", "FileHash"]);
    if hash.is_empty() {
        return None;
    }
    let raw_name = first_s(
        v,
        &["songname", "audio_name", "filename", "ori_audio_name", "title", "name"],
    );
    if raw_name.is_empty() {
        return None;
    }
    let title = title_from_name(&raw_name);
    let mut artist = first_s(v, &["author_name", "singername", "singer_name", "singer", "author"]);
    if artist.is_empty() {
        artist = v
            .get("authors")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("author_name").and_then(|x| x.as_str()))
                    .collect::<Vec<_>>()
                    .join("、")
            })
            .unwrap_or_default();
    }
    if artist.is_empty() {
        artist = raw_name
            .split(" - ")
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
    }
    let duration = n(v, "timelength")
        .max(n(v, "time_length"))
        .max(n(v, "timelen"))
        .max(n(v, "duration"));
    let duration_sec = if duration > 1000 {
        (duration / 1000).max(0) as u32
    } else {
        duration.max(0) as u32
    };
    let mut cover = first_s(
        v,
        &["sizable_cover", "album_sizable_cover", "cover", "imgurl", "image"],
    );
    if cover.is_empty() {
        cover = nested(nested(v, "trans_param"), "union_cover")
            .as_str()
            .unwrap_or("")
            .to_string();
    }
    Some(SearchSong {
        title,
        artist,
        artist_id: first_s(v, &["author_id", "singer_id", "singerid"]),
        album: first_s(v, &["album_name", "albumname"]),
        album_id: id_first(v, &["album_id", "albumid"]),
        hash,
        album_audio_id: id_first(v, &["album_audio_id", "mixsongid", "mix_id", "audio_id", "songid"]),
        duration_sec,
        pay_type: n(v, "pay_type").max(n(v, "feetype")),
        privilege: n(v, "privilege"),
        heat: n(v, "heat").max(n(v, "playcount")),
        cover,
    })
}

fn collect_songs(value: &Value, out: &mut Vec<SearchSong>, seen: &mut HashSet<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_songs(item, out, seen);
            }
        }
        Value::Object(map) => {
            if let Some(song) = parse_loose_song(value) {
                if seen.insert(song.hash.clone()) {
                    out.push(song);
                }
            }
            for child in map.values() {
                collect_songs(child, out, seen);
            }
        }
        _ => {}
    }
}

fn songs_from(value: &Value) -> Vec<SearchSong> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_songs(value, &mut out, &mut seen);
    out
}

fn collect_playlists(
    value: &Value,
    out: &mut Vec<crate::api_catalog::PublicPlaylist>,
    seen: &mut HashSet<String>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_playlists(item, out, seen);
            }
        }
        Value::Object(map) => {
            let gid = id_first(
                value,
                &["global_collection_id", "global_collection_id_str", "gid", "listid"],
            );
            let name = first_s(value, &["specialname", "name", "title", "listname"]);
            if !gid.is_empty() && !name.is_empty() {
                if seen.insert(gid.clone()) {
                    out.push(crate::api_catalog::PublicPlaylist {
                        global_collection_id: gid,
                        name,
                        cover: first_s(value, &["sizable_cover", "cover", "imgurl", "pic"]),
                        creator: first_s(value, &["nickname", "username", "create_user_name", "creator"]),
                        count: n(value, "song_count")
                            .max(n(value, "songcount"))
                            .max(n(value, "count"))
                            .max(0) as u32,
                        play_count: n(value, "play_count").max(n(value, "playcount")),
                        intro: first_s(value, &["intro", "description"]),
                        tags: first_s(value, &["tags", "tag"]),
                    });
                }
            }
            for child in map.values() {
                collect_playlists(child, out, seen);
            }
        }
        _ => {}
    }
}

pub fn playlists_from(value: &Value) -> Vec<crate::api_catalog::PublicPlaylist> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_playlists(value, &mut out, &mut seen);
    out
}

fn collect_albums(
    value: &Value,
    out: &mut Vec<crate::api_catalog::Album>,
    seen: &mut HashSet<String>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_albums(item, out, seen);
            }
        }
        Value::Object(map) => {
            let id = id_first(value, &["album_id", "albumid"]);
            let name = first_s(value, &["album_name", "albumname", "name"]);
            if !id.is_empty() && !name.is_empty() {
                if seen.insert(id.clone()) {
                    out.push(crate::api_catalog::Album {
                        album_id: id,
                        name,
                        artist: first_s(value, &["author_name", "singername", "singer_name"]),
                        cover: first_s(value, &["sizable_cover", "cover", "imgurl"]),
                        publish_date: first_s(value, &["publish_date", "publishtime", "publish_time"]),
                        song_count: n(value, "song_count")
                            .max(n(value, "songcount"))
                            .max(0) as u32,
                        intro: first_s(value, &["intro", "description"]),
                    });
                }
            }
            for child in map.values() {
                collect_albums(child, out, seen);
            }
        }
        _ => {}
    }
}

pub fn albums_from(value: &Value) -> Vec<crate::api_catalog::Album> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_albums(value, &mut out, &mut seen);
    out
}

fn collect_artists(
    value: &Value,
    out: &mut Vec<crate::api_catalog::Artist>,
    seen: &mut HashSet<String>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_artists(item, out, seen);
            }
        }
        Value::Object(map) => {
            let id = id_first(value, &["author_id", "singerid", "singer_id", "id"]);
            let name = first_s(value, &["author_name", "singername", "singer_name", "name"]);
            if !id.is_empty() && !name.is_empty() {
                if seen.insert(id.clone()) {
                    out.push(crate::api_catalog::Artist {
                        author_id: id,
                        name,
                        avatar: first_s(value, &["sizable_avatar", "avatar", "imgurl", "pic"]),
                        fans: n(value, "fansnums").max(n(value, "fans")),
                        song_count: n(value, "song_count")
                            .max(n(value, "AudioCount"))
                            .max(0) as u32,
                        album_count: n(value, "album_count")
                            .max(n(value, "AlbumCount"))
                            .max(0) as u32,
                        intro: first_s(value, &["intro", "description"]),
                    });
                }
            }
            for child in map.values() {
                collect_artists(child, out, seen);
            }
        }
        _ => {}
    }
}

pub fn artists_from(value: &Value) -> Vec<crate::api_catalog::Artist> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_artists(value, &mut out, &mut seen);
    out
}

fn collect_mvs(value: &Value, out: &mut Vec<crate::api_catalog::Mv>, seen: &mut HashSet<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_mvs(item, out, seen);
            }
        }
        Value::Object(map) => {
            let mut hash = first_s(value, &["mv_hash", "mvhash", "hash"]);
            if hash.is_empty() {
                let h264 = nested(value, "h264");
                hash = first_s(h264, &["fhd_hash", "hd_hash", "qhd_hash", "ld_hash", "sd_hash"]);
            }
            let name = first_s(value, &["mv_name", "video_name", "name", "songname", "title"]);
            if hash.len() >= 16 && !name.is_empty() {
                if seen.insert(hash.clone()) {
                    let duration = n(value, "duration").max(n(value, "timelength"));
                    out.push(crate::api_catalog::Mv {
                        mv_id: id_first(value, &["mv_id", "video_id", "id"]),
                        name,
                        artist: first_s(value, &["author_name", "singername", "singer_name", "user_name"]),
                        mv_hash: hash,
                        cover: first_s(value, &["sizable_cover", "cover", "imgurl", "pic"]),
                        duration_sec: if duration > 1000 {
                            (duration / 1000).max(0) as u32
                        } else {
                            duration.max(0) as u32
                        },
                        audio_hash: first_s(value, &["audio_hash", "audioHash", "audiohash"]),
                        album_audio_id: id_first(value, &["album_audio_id", "mixsongid"]),
                    });
                }
            }
            for child in map.values() {
                collect_mvs(child, out, seen);
            }
        }
        _ => {}
    }
}

pub fn mvs_from(value: &Value) -> Vec<crate::api_catalog::Mv> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_mvs(value, &mut out, &mut seen);
    out
}

pub fn tags_from(value: &Value) -> Vec<PlaylistTag> {
    fn walk(value: &Value, out: &mut Vec<PlaylistTag>, seen: &mut HashSet<String>) {
        match value {
            Value::Array(items) => {
                for item in items {
                    walk(item, out, seen);
                }
            }
            Value::Object(map) => {
                let id = id_first(value, &["tag_id", "tagid", "id"]);
                let name = first_s(value, &["tag_name", "tagname", "name", "title"]);
                if !id.is_empty() && !name.is_empty() && seen.insert(id.clone()) {
                    out.push(PlaylistTag {
                        tag_id: id,
                        name,
                        count: n(value, "count").max(n(value, "song_count")).max(0) as u32,
                    });
                }
                for child in map.values() {
                    walk(child, out, seen);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    walk(value, &mut out, &mut seen);
    out
}

fn first_climax(value: &Value) -> Option<Climax> {
    match value {
        Value::Array(items) => items.iter().find_map(first_climax),
        Value::Object(map) => {
            let start = n(value, "start_ms")
                .max(n(value, "start_time"))
                .max(n(value, "startTime"));
            let end = n(value, "end_ms")
                .max(n(value, "end_time"))
                .max(n(value, "endTime"));
            if start > 0 && end > start {
                return Some(Climax {
                    start_ms: start,
                    end_ms: end,
                });
            }
            map.values().find_map(first_climax)
        }
        _ => None,
    }
}

fn quality_label(q: &str) -> String {
    match q {
        "128" => "标准".into(),
        "320" => "高品质".into(),
        "flac" => "无损".into(),
        "high" => "Hi-Res".into(),
        "viper_tape" => "蝰蛇母带".into(),
        "viper_clear" => "蝰蛇超清".into(),
        "viper_atmos" => "蝰蛇全景声".into(),
        "multitrack" => "多轨".into(),
        "super" => "超清".into(),
        other => other.to_string(),
    }
}

fn format_size(bytes: i64) -> String {
    if bytes <= 0 {
        return String::new();
    }
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1}G", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1}M", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.1}K", bytes as f64 / 1024.0)
    }
}

fn quality_detail_from(value: &Value) -> QualityDetail {
    fn find_resource(value: &Value) -> Option<&Value> {
        match value {
            Value::Array(items) => items.iter().find_map(find_resource),
            Value::Object(map) => {
                if map.get("relate_goods").is_some() {
                    return Some(value);
                }
                map.values().find_map(find_resource)
            }
            _ => None,
        }
    }
    let Some(resource) = find_resource(value) else {
        return QualityDetail::default();
    };
    let goods = resource
        .get("relate_goods")
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default();
    let mut options = Vec::new();
    for item in &goods {
        let quality = s(item, "quality");
        if quality.is_empty() {
            continue;
        }
        let privilege = n(item, "privilege");
        let status = n(item, "status");
        let info = nested(item, "info");
        let free_listen = quality == "128" && privilege != 0;
        options.push(QualityOption {
            quality: quality.clone(),
            label: quality_label(&quality),
            exists: true,
            need_vip: privilege != 0,
            obtainable: free_listen || (privilege == 0 && status != 0),
            free_listen,
            bitrate: n(info, "bitrate"),
            size_text: format_size(n(info, "filesize")),
        });
    }
    let best = options
        .iter()
        .filter(|x| x.obtainable)
        .max_by_key(|x| match x.quality.as_str() {
            "128" => 2,
            "320" => 4,
            "flac" => 5,
            "high" => 6,
            _ => 7,
        })
        .map(|x| x.quality.clone())
        .unwrap_or_default();
    QualityDetail {
        free_song: options.iter().all(|x| !x.need_vip),
        best_free_quality: best,
        options,
    }
}

/* ---------------- Client 扩展 ---------------- */

impl Client {
    fn ensure_login_extra(&self) -> Result<()> {
        if self.userid() == 0 || self.token().is_empty() {
            return Err(api_err(-401, "请先登录酷狗账号"));
        }
        Ok(())
    }

    /// 概念版云同步听歌历史（不是排行）。
    pub async fn cloud_history(&self, limit: u32) -> Result<Vec<SearchSong>> {
        self.ensure_login_extra()?;
        let body = json!({
            "token": self.token(),
            "userid": self.userid(),
            "source_classify": "app",
            "to_subdivide_sr": 1,
        })
        .to_string();
        let v = self
            .call_json(
                GATEWAY,
                "/playhistory/v1/get_songs",
                self.defaults(),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;
        let mut songs = songs_from(&v);
        songs.truncate(limit.clamp(1, 200) as usize);
        Ok(songs)
    }

    /// 手机端首页的「继续播放」。
    pub async fn continue_playing(&self, limit: u32) -> Result<Vec<SearchSong>> {
        self.ensure_login_extra()?;
        let body = json!({
            "area_code": "1",
            "sources": ["pc", "mobile", "tv", "car"],
            "userid": self.userid(),
            "ret_info": 1,
            "token": self.token(),
            "pagesize": limit.clamp(1, 50),
        })
        .to_string();
        let v = self
            .call_json(
                GATEWAY,
                "/playque/devque/v1/get_latest_songs",
                self.defaults(),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;
        Ok(songs_from(&v))
    }

    /// 概念版听歌排行：type=0 最近一周，1 累计总榜。
    pub async fn listen_rank(&self, list_type: u32) -> Result<Vec<SearchSong>> {
        self.ensure_login_extra()?;
        let ct = now_secs();
        let p = rsa_raw_hex_right_pad(
            json!({ "clienttime": ct, "token": self.token() })
                .to_string()
                .as_bytes(),
        )?
        .to_uppercase();
        let body = json!({
            "userid": self.userid(),
            "t_userid": self.userid(),
            "p": p,
            "area_code": "1",
            "list_type": list_type,
            "cover": 2,
            "concept": "1",
        })
        .to_string();
        let mut params: Params = Vec::new();
        params.push(("dfid".into(), if self.device.dfid.is_empty() { "-".into() } else { self.device.dfid.clone() }));
        params.push(("appid".into(), APPID.to_string()));
        params.push(("mid".into(), self.device.mid.clone()));
        params.push(("clientver".into(), "11621".into()));
        params.push(("plat".into(), "1070".into()));
        params.push(("clienttime".into(), ct.to_string()));
        params.push(("uuid".into(), "-".into()));
        let v = self
            .call_json_ext(
                "https://listenservice.kugou.com",
                "/v3/get_list",
                params,
                Signing::Android,
                Some(&body),
                None,
                None,
                &[("User-Agent", "Android16-1070-11621-130-0-RecentPlayRankProtocol")],
            )
            .await?;
        Ok(songs_from(&v))
    }

    pub async fn listen_total(&self) -> Result<ListenTotal> {
        self.ensure_login_extra()?;
        let ct = now_secs();
        let p = rsa_raw_hex_right_pad(
            json!({ "clienttime": ct, "token": self.token() })
                .to_string()
                .as_bytes(),
        )?
        .to_uppercase();
        let body = json!({
            "userid": self.userid(),
            "t_userid": self.userid(),
            "p": p,
            "area_code": "1",
            "list_type": 1,
            "cover": 2,
            "concept": "1",
        })
        .to_string();
        let mut params: Params = Vec::new();
        params.push(("dfid".into(), if self.device.dfid.is_empty() { "-".into() } else { self.device.dfid.clone() }));
        params.push(("appid".into(), APPID.to_string()));
        params.push(("mid".into(), self.device.mid.clone()));
        params.push(("clientver".into(), "11621".into()));
        params.push(("plat".into(), "1070".into()));
        params.push(("clienttime".into(), ct.to_string()));
        params.push(("uuid".into(), "-".into()));
        let v = self
            .call_json_ext(
                "https://listenservice.kugou.com",
                "/v3/get_listen_total",
                params,
                Signing::Android,
                Some(&body),
                None,
                None,
                &[("User-Agent", "Android16-1070-11621-130-0-RecentPlayRankProtocol")],
            )
            .await?;
        let data = nested(&v, "data");
        let covers = s(data, "cover")
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect();
        Ok(ListenTotal {
            listen_total: n(data, "listen_total"),
            covers,
        })
    }

    pub async fn followed_artists(&self) -> Result<Vec<crate::api_catalog::Artist>> {
        self.ensure_login_extra()?;
        let ct = now_secs();
        let p = rsa_raw_hex_right_pad(
            json!({ "clienttime": ct, "token": self.token() })
                .to_string()
                .as_bytes(),
        )?
        .to_uppercase();
        let body = json!({
            "merge": 2,
            "need_iden_type": 1,
            "ext_params": "k_pic,jumptype,singerid,score",
            "userid": self.userid(),
            "type": 0,
            "id_type": 0,
            "p": p,
        })
        .to_string();
        let params = merge(self.defaults(), vec![("plat".into(), "1".into())]);
        let v = self
            .call_json(
                GATEWAY,
                "/v4/follow_list",
                params,
                Signing::Android,
                Some(&body),
                Some("relationuser.kugou.com"),
            )
            .await?;
        Ok(artists_from(&v))
    }

    pub async fn followed_newsongs(&self, pagesize: u32) -> Result<Vec<SearchSong>> {
        self.ensure_login_extra()?;
        let body = json!({ "last_album_id": 0 }).to_string();
        let mut params = self.defaults();
        params.push(("last_album_id".into(), "0".into()));
        params.push(("page_size".into(), pagesize.clamp(1, 50).to_string()));
        params.push(("opt_sort".into(), "1".into()));
        let v = self
            .call_json(GATEWAY, "/feed/v1/follow/newsong_album_list", params, Signing::Android, Some(&body), None)
            .await?;
        Ok(songs_from(&v))
    }

    pub async fn purchased_songs(&self, page: u32, pagesize: u32) -> Result<Vec<SearchSong>> {
        self.ensure_login_extra()?;
        let body = json!({
            "appid": APPID,
            "userid": self.userid(),
            "token": self.token(),
            "page": page.max(1),
            "pagesize": pagesize.clamp(1, 50),
            "clientver": CLIENTVER.to_string(),
            "deleted": 0,
            "need_audio_info": 1,
            "area_code": "1",
        })
        .to_string();
        let v = self
            .call_json(GATEWAY, "/openapi/copyright/v1/audio/get_goods", self.defaults(), Signing::Android, Some(&body), None)
            .await?;
        Ok(songs_from(&v))
    }

    pub async fn purchased_albums(&self, page: u32, pagesize: u32) -> Result<Vec<crate::api_catalog::Album>> {
        self.ensure_login_extra()?;
        let body = json!({
            "appid": APPID,
            "userid": self.userid(),
            "token": self.token(),
            "page": page.max(1),
            "pagesize": pagesize.clamp(1, 50),
            "clientver": CLIENTVER.to_string(),
            "deleted": 0,
        })
        .to_string();
        let v = self
            .call_json(GATEWAY, "/openapi/v1/copyright/get_album_goods", self.defaults(), Signing::Android, Some(&body), None)
            .await?;
        Ok(albums_from(&v))
    }

    pub async fn artist_albums(
        &self,
        author_id: &str,
        page: u32,
        pagesize: u32,
        sort: &str,
    ) -> Result<Vec<crate::api_catalog::Album>> {
        let body = json!({
            "author_id": author_id,
            "pagesize": pagesize.clamp(1, 50),
            "page": page.max(1),
            "sort": if sort == "hot" { 3 } else { 1 },
            "category": 1,
            "area_code": "all",
        })
        .to_string();
        let v = self
            .call_json_tid(GATEWAY, "/kmr/v1/author/albums", self.defaults(), Signing::Android, Some(&body), Some("openapi.kugou.com"), Some("36"))
            .await?;
        Ok(albums_from(&v))
    }

    pub async fn artist_videos(
        &self,
        author_id: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<Vec<crate::api_catalog::Mv>> {
        let mut params = self.defaults();
        params.push(("author_id".into(), author_id.to_string()));
        params.push(("is_fanmade".into(), String::new()));
        params.push(("tag_idx".into(), String::new()));
        params.push(("pagesize".into(), pagesize.clamp(1, 50).to_string()));
        params.push(("page".into(), page.max(1).to_string()));
        let v = self
            .call_json("https://openapicdn.kugou.com", "/kmr/v1/author/videos", params, Signing::Android, None, None)
            .await?;
        Ok(mvs_from(&v))
    }

    pub async fn artist_list(&self, region: u32, sex: u32) -> Result<Vec<crate::api_catalog::Artist>> {
        let mut params = self.defaults();
        params.push(("musician".into(), "0".into()));
        params.push(("sextype".into(), sex.to_string()));
        params.push(("showtype".into(), "2".into()));
        params.push(("type".into(), region.to_string()));
        params.push(("hotsize".into(), "60".into()));
        let v = self
            .call_json(GATEWAY, "/ocean/v6/singer/list", params, Signing::Android, None, None)
            .await?;
        Ok(artists_from(&v))
    }

    async fn follow_action(&self, author_id: &str, follow: bool) -> Result<()> {
        self.ensure_login_extra()?;
        let ct = now_secs();
        let temp_key = random_lower_alnum(16);
        let key_hex = md5_hex(&temp_key);
        let plaintext = json!({
            "singerid": author_id.parse::<i64>().unwrap_or(0),
            "token": self.token(),
        })
        .to_string();
        let aes = aes256_hex(
            plaintext.as_bytes(),
            key_hex.as_bytes(),
            &key_hex.as_bytes()[16..32],
        )?;
        let p = rsa_pkcs1_hex(
            json!({ "clienttime": ct, "key": temp_key })
                .to_string()
                .as_bytes(),
        )?
        .to_uppercase();
        let body = json!({
            "plat": 0,
            "userid": self.userid(),
            "singerid": author_id.parse::<i64>().unwrap_or(0),
            "source": 7,
            "p": p,
            "params": aes,
        })
        .to_string();
        let path = if follow {
            "/followservice/v3/follow_singer"
        } else {
            "/followservice/v3/unfollow_singer"
        };
        let params = merge(self.defaults(), vec![("clienttime".into(), ct.to_string())]);
        let v = self
            .call_json(GATEWAY, path, params, Signing::Android, Some(&body), None)
            .await?;
        if v.get("status").and_then(|x| x.as_i64()).unwrap_or(1) == 0 {
            return Err(api_err(-1, v.get("error").and_then(|x| x.as_str()).unwrap_or("关注操作失败")));
        }
        Ok(())
    }

    pub async fn follow_artist(&self, author_id: &str) -> Result<()> {
        self.follow_action(author_id, true).await
    }

    pub async fn unfollow_artist(&self, author_id: &str) -> Result<()> {
        self.follow_action(author_id, false).await
    }

    pub async fn playlist_tags(&self) -> Result<Vec<PlaylistTag>> {
        let body = json!({ "tag_type": "collection", "tag_id": 0, "source": 3 }).to_string();
        let v = self
            .call_json(GATEWAY, "/pubsongs/v1/get_tags_by_type", self.defaults(), Signing::Android, Some(&body), None)
            .await?;
        Ok(tags_from(&v))
    }

    pub async fn discover_playlists(&self, category_id: i64, page: u32, pagesize: u32) -> Result<Vec<crate::api_catalog::PublicPlaylist>> {
        let ct = now_secs().to_string();
        let body = json!({
            "appid": APPID,
            "mid": self.device.mid,
            "clientver": CLIENTVER,
            "platform": "android",
            "clienttime": ct,
            "userid": self.userid(),
            "module_id": 1,
            "page": page.max(1),
            "pagesize": pagesize.clamp(1, 50),
            "key": sign_params_key(&ct),
            "special_recommend": {
                "withtag": 1,
                "withsong": 1,
                "sort": 1,
                "ugc": 1,
                "is_selected": 0,
                "withrecommend": 1,
                "area_code": 1,
                "categoryid": category_id,
            },
            "req_multi": 1,
            "retrun_min": 5,
            "return_special_falg": 1,
        })
        .to_string();
        let v = self
            .call_json(GATEWAY, "/v2/special_recommend", self.defaults(), Signing::Android, Some(&body), Some("specialrec.service.kugou.com"))
            .await?;
        Ok(playlists_from(&v))
    }

    pub async fn similar_playlists(&self, gid: &str) -> Result<Vec<crate::api_catalog::PublicPlaylist>> {
        let ct = now_secs() * 1000;
        let body = json!({
            "appid": APPID,
            "clientver": CLIENTVER,
            "clienttime": ct,
            "key": sign_params_key(&ct.to_string()),
            "userid": self.userid(),
            "ugc": 1,
            "show_list": 1,
            "need_songs": 1,
            "data": [{ "global_collection_id": gid }],
        })
        .to_string();
        let v = self
            .call_json(GATEWAY, "/pubsongs/v1/kmr_get_similar_lists", self.defaults(), Signing::Android, Some(&body), None)
            .await?;
        Ok(playlists_from(&v))
    }

    pub async fn theme_playlists(&self) -> Result<Vec<crate::api_catalog::PublicPlaylist>> {
        let ct = now_secs() * 1000;
        let body = json!({
            "platform": "android",
            "clientver": CLIENTVER,
            "clienttime": ct,
            "area_code": 1,
            "module_id": 1,
            "userid": self.userid(),
        })
        .to_string();
        let v = self
            .call_json(GATEWAY, "/v2/getthemelist", self.defaults(), Signing::Android, Some(&body), Some("everydayrec.service.kugou.com"))
            .await?;
        Ok(playlists_from(&v))
    }

    pub async fn effect_playlists(&self, page: u32, pagesize: u32) -> Result<Vec<crate::api_catalog::PublicPlaylist>> {
        let body = json!({ "page": page.max(1), "pagesize": pagesize.clamp(1, 50) }).to_string();
        let v = self
            .call_json(GATEWAY, "/pubsongs/v1/get_sound_effect_list", self.defaults(), Signing::Android, Some(&body), None)
            .await?;
        Ok(playlists_from(&v))
    }

    pub async fn daily_playlist(&self) -> Result<DailyPlaylist> {
        let songs = self.daily_recommend().await?;
        let cover = songs
            .iter()
            .find(|x| !x.cover.is_empty())
            .map(|x| x.cover.clone())
            .unwrap_or_default();
        Ok(DailyPlaylist {
            name: "每日推荐".into(),
            cover,
            total: songs.len() as u32,
            songs,
        })
    }

    pub async fn song_climax(&self, hash: &str) -> Result<Option<Climax>> {
        let mut params = self.defaults();
        params.push((
            "data".into(),
            json!([{ "hash": hash }]).to_string(),
        ));
        let v = self
            .call_json("https://expendablekmrcdn.kugou.com", "/v1/audio_climax/audio", params, Signing::Android, None, None)
            .await?;
        Ok(first_climax(&v))
    }

    /// 更多版本。这个接口使用自己的签名盐，必须手算 signature。
    pub async fn song_versions(&self, album_audio_id: &str, page: u32, pagesize: u32) -> Result<Vec<SearchSong>> {
        let mut params: Params = Vec::new();
        let id = album_audio_id.parse::<i64>().unwrap_or(0);
        params.push(("album_audio_id".into(), id.to_string()));
        params.push(("appid".into(), "1005".into()));
        params.push(("area_code".into(), "1".into()));
        params.push(("clientver".into(), "12329".into()));
        params.push(("page".into(), page.max(1).to_string()));
        params.push(("pagesize".into(), pagesize.clamp(1, 50).to_string()));
        params.push(("show_input".into(), "1".into()));
        params.push(("show_type".into(), "0".into()));
        params.push(("sort".into(), "1".into()));
        params.push(("type".into(), "0".into()));
        params.push(("version".into(), "1".into()));
        let salt = "OIlwieks28dk2k092lksi2UIkp";
        let mut items: Vec<String> = params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        items.sort();
        params.push((
            "signature".into(),
            md5_hex(&format!("{salt}{}{salt}", items.join(""))),
        ));
        let v = self
            .call_json_ext(
                "https://listkmrp3cdnretry.kugou.com",
                "/v3/album_audio/related",
                params,
                Signing::None,
                None,
                None,
                None,
                &[],
            )
            .await?;
        Ok(songs_from(&v))
    }

    pub async fn quality_detail(&self, hash: &str) -> Result<QualityDetail> {
        let body = json!({
            "appid": APPID,
            "area_code": 1,
            "behavior": "play",
            "clientver": CLIENTVER,
            "need_hash_offset": 1,
            "relate": 1,
            "support_verify": 1,
            "resource": [{
                "type": "audio",
                "page_id": 0,
                "hash": hash,
                "album_id": 0,
            }],
            "qualities": ["128", "320", "flac", "high", "viper_atmos", "viper_tape", "viper_clear", "super", "multitrack"],
        })
        .to_string();
        let v = self
            .call_json_ext(
                GATEWAY,
                "/v2/get_res_privilege/lite",
                self.defaults(),
                Signing::Android,
                Some(&body),
                Some("media.store.kugou.com"),
                None,
                &[],
            )
            .await?;
        Ok(quality_detail_from(&v))
    }

    pub async fn mv_detail(&self, mv_id: &str) -> Result<Option<MvDetail>> {
        let ct = now_secs();
        let uuid = md5_hex(&format!(
            "{}{}",
            if self.device.dfid.is_empty() { "-" } else { &self.device.dfid },
            self.device.mid
        ));
        let body = json!({
            "appid": APPID,
            "clientver": CLIENTVER,
            "clienttime": ct,
            "mid": self.device.mid,
            "uuid": uuid,
            "dfid": if self.device.dfid.is_empty() { "-" } else { self.device.dfid.as_str() },
            "token": self.token(),
            "key": sign_params_key(&ct.to_string()),
            "show_resolution": 1,
            "data": [{ "video_id": mv_id }],
        })
        .to_string();
        let v = self
            .call_json_ext(
                GATEWAY,
                "/v1/video",
                Vec::new(),
                Signing::Android,
                Some(&body),
                Some("kmr.service.kugou.com"),
                None,
                &[
                    ("mid", self.device.mid.as_str()),
                    ("dfid", if self.device.dfid.is_empty() { "-" } else { self.device.dfid.as_str() }),
                ],
            )
            .await?;
        fn find(value: &Value) -> Option<&Value> {
            match value {
                Value::Array(items) => items.iter().find_map(find),
                Value::Object(map) => {
                    if map.get("video_id").is_some() || map.get("mv_id").is_some() {
                        return Some(value);
                    }
                    map.values().find_map(find)
                }
                _ => None,
            }
        }
        let Some(d) = find(&v) else { return Ok(None) };
        Ok(Some(MvDetail {
            mv_id: id_first(d, &["video_id", "mv_id", "id"]),
            name: first_s(d, &["video_name", "mv_name", "name", "title"]),
            artist: first_s(d, &["author_name", "singername", "singer_name"]),
            cover: first_s(d, &["sizable_cover", "cover", "imgurl", "pic"]),
            description: first_s(d, &["description", "intro", "remark"]),
            publish_time: first_s(d, &["publish_time", "publishtime", "create_time"]),
            play_count: n(d, "play_count").max(n(d, "playcount")),
            duration_sec: (n(d, "duration").max(n(d, "timelength")) / 1000).max(0) as u32,
        }))
    }
}
