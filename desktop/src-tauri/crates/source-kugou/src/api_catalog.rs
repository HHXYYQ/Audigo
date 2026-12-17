//! 推荐、搜索分类、专辑 / 歌手 / 公开歌单 / MV。
//!
//! 这些接口和播放主链路无关，单独放一个文件，避免 `api.rs` 继续膨胀。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{SearchSong, UserList};
use crate::config::{GATEWAY, OPENAPI, V3_BASE};
use crate::device::{now_secs, Params};
use crate::error::{api_err, Error, Result};
use crate::http::{Client, Signing};
use crate::sign::{sign_key_default, sign_params_key};

/* ---------------- DTO ---------------- */

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SongPage {
    pub total: u32,
    pub songs: Vec<SearchSong>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Album {
    pub album_id: String,
    pub name: String,
    pub artist: String,
    pub cover: String,
    pub publish_date: String,
    pub song_count: u32,
    pub intro: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AlbumPage {
    pub total: u32,
    pub items: Vec<Album>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Artist {
    pub author_id: String,
    pub name: String,
    pub avatar: String,
    pub fans: i64,
    pub song_count: u32,
    pub album_count: u32,
    pub intro: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArtistPage {
    pub total: u32,
    pub items: Vec<Artist>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PublicPlaylist {
    pub global_collection_id: String,
    pub name: String,
    pub cover: String,
    pub creator: String,
    pub count: u32,
    pub play_count: i64,
    pub intro: String,
    pub tags: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistPage {
    pub total: u32,
    pub items: Vec<PublicPlaylist>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mv {
    pub mv_id: String,
    pub name: String,
    pub artist: String,
    pub mv_hash: String,
    pub cover: String,
    pub duration_sec: u32,
    pub audio_hash: String,
    pub album_audio_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MvPage {
    pub total: u32,
    pub items: Vec<Mv>,
}

/* ---------------- helpers ---------------- */

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

/// MV 封面地址是按 MvHash 分片存的：`/mvpic/ab/cd/<md5>.jpg`。
/// 搜索返回的 `Pic` 字段（时间戳文件名）不能直接用，拼出来只有默认占位图。
fn mv_pic(hash: &str) -> String {
    let h = hash.trim().to_ascii_lowercase();
    if h.len() >= 4 && h.is_ascii() {
        format!(
            "https://imge.kugou.com/mvpic/{}/{}/{}.jpg",
            &h[0..2],
            &h[2..4],
            h
        )
    } else {
        String::new()
    }
}

fn first_s(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        let val = s(v, k);
        if !val.is_empty() && val != "0" && val != "null" {
            return val;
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
        let id = id_text(v, k);
        if !id.is_empty() && id != "0" {
            return id;
        }
    }
    String::new()
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn nested<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&Value::Null)
}

/// 推荐流（每日 / FM / AI）里的小写字段。
fn parse_rec_song(v: &Value) -> SearchSong {
    let title = first_s(v, &["songname", "ori_audio_name", "audio_name", "name"]);
    let album = first_s(v, &["album_name"]);
    let hash = s(v, "hash");
    let album_audio_id = id_first(v, &["album_audio_id", "mixsongid"]);
    let sec = num(v, "time_length");
    let ms = num(v, "timelength").max(num(v, "timelength_320"));
    let duration_sec = if sec > 0 {
        sec as u32
    } else {
        (ms / 1000).max(0) as u32
    };
    let cover = first_s(v, &["sizable_cover", "cover"]);
    let cover = if cover.is_empty() {
        nested(nested(v, "trans_param"), "union_cover")
            .as_str()
            .unwrap_or("")
            .to_string()
    } else {
        cover
    };
    SearchSong {
        title,
        artist: first_s(v, &["author_name", "singername"]),
        artist_id: first_s(v, &["author_id", "singer_id"]),
        album,
        album_id: id_first(v, &["album_id"]),
        hash,
        album_audio_id,
        duration_sec,
        pay_type: num(v, "pay_type"),
        privilege: num(v, "privilege"),
        heat: num(v, "heat"),
        cover,
    }
}

fn parse_top_song(v: &Value) -> SearchSong {
    let artist = {
        let a = s(v, "author_name");
        if !a.is_empty() {
            a
        } else {
            v.get("authors")
                .and_then(|x| x.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("author_name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join("、")
                })
                .unwrap_or_default()
        }
    };
    SearchSong {
        title: s(v, "songname"),
        artist,
        artist_id: v
            .get("authors")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .map(|a| id_text(a, "author_id"))
            .unwrap_or_default(),
        album: s(v, "album_name"),
        album_id: id_text(v, "album_id"),
        hash: s(v, "hash"),
        album_audio_id: id_text(v, "album_audio_id"),
        duration_sec: (num(v, "timelength") / 1000).max(0) as u32,
        pay_type: num(v, "pay_type"),
        privilege: num(v, "privilege"),
        heat: 0,
        cover: first_s(v, &["album_sizable_cover", "sizable_cover"]),
    }
}

fn parse_artist_song(v: &Value) -> SearchSong {
    let cover = {
        let c = first_s(v, &["album_sizable_cover", "sizable_cover"]);
        if c.is_empty() {
            nested(nested(v, "trans_param"), "union_cover")
                .as_str()
                .unwrap_or("")
                .to_string()
        } else {
            c
        }
    };
    SearchSong {
        title: first_s(v, &["audio_name", "songname"]),
        artist: first_s(v, &["author_name", "singername"]),
        artist_id: first_s(v, &["author_id"]),
        album: s(v, "album_name"),
        album_id: id_first(v, &["album_id"]),
        hash: s(v, "hash"),
        album_audio_id: id_first(v, &["album_audio_id", "mixsongid"]),
        duration_sec: (num(v, "timelength").max(num(v, "timelength_320")) / 1000).max(0) as u32,
        pay_type: num(v, "pay_type"),
        privilege: num(v, "privilege"),
        heat: num(v, "playcount"),
        cover,
    }
}

/// 专辑歌曲是嵌套结构：`base` + `audio_info` + `album_info`。
fn parse_album_song(v: &Value) -> SearchSong {
    let base = nested(v, "base");
    let info = nested(v, "audio_info");
    let album = nested(v, "album_info");
    SearchSong {
        title: first_s(base, &["audio_name", "songname"]),
        artist: first_s(base, &["author_name", "singername"]),
        artist_id: id_first(base, &["author_id"]),
        album: s(album, "album_name"),
        album_id: id_first(album, &["album_id"]),
        hash: first_s(info, &["hash", "hash_128"]),
        album_audio_id: id_text(base, "album_audio_id"),
        duration_sec: (num(info, "duration").max(num(info, "duration_320")) / 1000).max(0) as u32,
        pay_type: num(nested(v, "deprecated"), "pay_type"),
        privilege: num(nested(v, "copyright"), "privilege"),
        heat: 0,
        cover: s(album, "cover"),
    }
}

fn parse_playlist_song(v: &Value) -> SearchSong {
    let raw = s(v, "name");
    let stem = raw
        .strip_suffix(".mp3")
        .or_else(|| raw.strip_suffix(".MP3"))
        .unwrap_or(&raw)
        .to_string();
    let parts: Vec<&str> = stem.split(" - ").collect();
    let file_title = parts
        .get(1)
        .map(|x| x.trim().to_string())
        .unwrap_or_default();
    let singer = v
        .get("singerinfo")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join("、")
        })
        .unwrap_or_default();
    let artist = if singer.is_empty() {
        parts
            .first()
            .map(|x| x.trim().to_string())
            .unwrap_or_default()
    } else {
        singer
    };
    let album = nested(v, "albuminfo")
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let cover = nested(nested(v, "trans_param"), "union_cover")
        .as_str()
        .unwrap_or("")
        .to_string();
    let cover = if cover.is_empty() {
        s(v, "cover")
    } else {
        cover
    };
    SearchSong {
        title: if file_title.is_empty() {
            stem
        } else {
            file_title
        },
        artist,
        artist_id: v
            .get("singerinfo")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .map(|a| id_text(a, "id"))
            .unwrap_or_default(),
        album,
        album_id: v
            .get("albuminfo")
            .map(|a| id_text(a, "id"))
            .unwrap_or_default(),
        hash: s(v, "hash"),
        album_audio_id: id_text(v, "mixsongid"),
        duration_sec: (num(v, "timelen") / 1000).max(0) as u32,
        pay_type: num(v, "feetype"),
        privilege: num(v, "privilege"),
        heat: num(v, "heat"),
        cover,
    }
}

fn artist_from(v: &Value, id_key: &str, name_key: &str, avatar_key: &str) -> Artist {
    Artist {
        author_id: id_text(v, id_key),
        name: s(v, name_key),
        avatar: s(v, avatar_key),
        fans: num(v, "FansNum").max(num(v, "fansnums")),
        song_count: num(v, "AudioCount").max(num(v, "song_count")).max(0) as u32,
        album_count: num(v, "AlbumCount").max(num(v, "album_count")).max(0) as u32,
        intro: s(v, "intro"),
    }
}

/* ---------------- 推荐 ---------------- */

impl Client {
    pub async fn daily_recommend(&self) -> Result<Vec<SearchSong>> {
        let body = json!({ "platform": "ios" }).to_string();
        let v = self
            .call_json(
                GATEWAY,
                "/everyday_song_recommend",
                self.defaults(),
                Signing::Android,
                Some(&body),
                Some("everydayrec.service.kugou.com"),
            )
            .await?;
        let list = v
            .get("data")
            .and_then(|d| d.get("song_list"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(parse_rec_song).collect())
    }

    /// 私人 FM。概念版不走 android 的 u_info，用 ios 平台即可免登录拿到歌曲。
    pub async fn personal_fm(&self) -> Result<Vec<SearchSong>> {
        let ts = now_secs() * 1000;
        let mut body = json!({
            "appid": crate::config::APPID,
            "clienttime": ts,
            "mid": self.device.mid,
            "action": "play",
            "recommend_source_locked": 0,
            "song_pool_id": 0,
            "callerid": 0,
            "m_type": 1,
            "platform": "ios",
            "area_code": 1,
            "remain_songcnt": 0,
            "clientver": crate::config::CLIENTVER,
            "is_overplay": 0,
            "mode": "normal",
            "fakem": "ca981cfc583a4c37f28d2d49000013c16a0a",
            "key": sign_params_key(&ts.to_string()),
        });
        if self.userid() > 0 {
            body["userid"] = json!(self.userid());
            body["kguid"] = json!(self.userid());
        }
        if !self.token().is_empty() {
            body["token"] = json!(self.token());
        }
        let v = self
            .call_json(
                GATEWAY,
                "/v2/personal_recommend",
                self.defaults(),
                Signing::Android,
                Some(&body.to_string()),
                Some("persnfm.service.kugou.com"),
            )
            .await?;
        let list = v
            .get("data")
            .and_then(|d| d.get("song_list"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(parse_rec_song).collect())
    }

    /// AI 推荐（短列表，6 首左右）。
    pub async fn ai_recommend(&self) -> Result<Vec<SearchSong>> {
        let ts = now_secs() * 1000;
        let body = json!({
            "platform": "ios",
            "clientver": crate::config::CLIENTVER,
            "clienttime": ts,
            "userid": 0,
            "client_playlist": [],
            "source_type": 2,
            "playlist_ver": 2,
            "area_code": 1,
            "appid": crate::config::APPID,
            "key": sign_params_key(&ts.to_string()),
            "mid": self.device.mid,
            "recommend_source": [{ "ID": 0 }],
        })
        .to_string();
        // 这个接口在上游走 `clearDefaultParams`：query 里只留签名，
        // 但 dfid / mid 仍要作为请求头带过去。
        let v = self
            .call_json_ext(
                GATEWAY,
                "/recommend",
                Vec::new(),
                Signing::Android,
                Some(&body),
                Some("songlistairec.kugou.com"),
                None,
                &[
                    ("mid", self.device.mid.as_str()),
                    ("dfid", self.device.dfid.as_str()),
                ],
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] ai_recommend => {v}");
        }
        let list = v
            .get("data")
            .and_then(|d| d.get("song_list"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(list.iter().map(parse_rec_song).collect())
    }

    /* ---------------- 新歌 / 新碟 ---------------- */

    /// 新歌速递。`rank_id`：0 全部 / 21608 华语 / 28 欧美 / 24045 韩国 / 24047 日本。
    pub async fn new_songs(&self, rank_id: i32, page: u32, pagesize: u32) -> Result<SongPage> {
        let body = json!({
            "show_video": 1,
            "filter_original_remarks": 1,
            "user_id": self.userid(),
            "page": page.max(1),
            "pagesize": pagesize.clamp(1, 100),
            "rank_id": rank_id,
            "area_code": "1",
        })
        .to_string();
        let v = self
            .call_json(
                GATEWAY,
                "/musicadservice/container/v1/newsong_publish",
                self.defaults(),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;
        let list = v
            .get("data")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(SongPage {
            total: list.len() as u32,
            songs: list.iter().map(parse_top_song).collect(),
        })
    }

    /// 新碟上架：老 v3 接口，免签名，字段够用。
    pub async fn new_albums(&self, page: u32, pagesize: u32) -> Result<AlbumPage> {
        let url = format!(
            "{V3_BASE}/api/v3/album/list?page={}&pagesize={}&plat=0",
            page.max(1),
            pagesize.clamp(1, 50)
        );
        let v = self.http.get(url).send().await?.json::<Value>().await?;
        let data = nested(&v, "data");
        let list = data
            .get("info")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(AlbumPage {
            total: num(data, "total").max(0) as u32,
            items: list
                .iter()
                .map(|a| Album {
                    album_id: id_text(a, "albumid"),
                    name: s(a, "albumname"),
                    artist: first_s(a, &["singername", "singer_name"]),
                    cover: s(a, "imgurl"),
                    publish_date: first_s(a, &["publishtime", "publish_time"]),
                    song_count: 0,
                    intro: s(a, "intro"),
                })
                .collect(),
        })
    }

    /* ---------------- 专辑 ---------------- */

    pub async fn album_detail(&self, album_id: &str) -> Result<Album> {
        let body = json!({
            "data": [{ "album_id": album_id }],
            "is_buy": 0,
            "fields": "album_id,album_name,publish_date,sizable_cover,intro,language,is_publish,heat,type,quality,authors,exclusive,author_name,trans_param",
        })
        .to_string();
        let v = self
            .call_json_tid(
                GATEWAY,
                "/kmr/v2/albums",
                self.defaults(),
                Signing::Android,
                Some(&body),
                Some("openapi.kugou.com"),
                Some("255"),
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] album_detail => {v}");
        }
        let item = v
            .get("data")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .ok_or_else(|| api_err(-404, "专辑不存在"))?;
        Ok(Album {
            album_id: id_text(item, "album_id"),
            name: s(item, "album_name"),
            artist: {
                let mut a = s(item, "author_name");
                if a.is_empty() {
                    a = item
                        .get("authors")
                        .and_then(|x| x.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.get("author_name").and_then(|n| n.as_str()))
                                .collect::<Vec<_>>()
                                .join("、")
                        })
                        .unwrap_or_default();
                }
                a
            },
            cover: first_s(item, &["sizable_cover", "cover"]),
            publish_date: s(item, "publish_date"),
            song_count: num(item, "song_count").max(0) as u32,
            intro: s(item, "intro"),
        })
    }

    pub async fn album_songs(&self, album_id: &str, page: u32, pagesize: u32) -> Result<SongPage> {
        let body = json!({
            "album_id": album_id,
            "is_buy": "",
            "page": page.max(1).to_string(),
            "pagesize": pagesize.clamp(1, 100).to_string(),
        })
        .to_string();
        // 开放平台这个接口对登录参数敏感，按上游匿名请求只带设备和版本。
        let mut params = crate::device::default_params(&self.device, None);
        crate::device::set(&mut params, "dfid", "-");
        let v = self
            .call_json_tid(
                GATEWAY,
                "/v1/album_audio/lite",
                params,
                Signing::Android,
                Some(&body),
                Some("openapi.kugou.com"),
                Some("255"),
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] album_songs => {v}");
        }
        let data = nested(&v, "data");
        let list = data
            .get("songs")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(SongPage {
            total: num(data, "total").max(0) as u32,
            songs: list.iter().map(parse_album_song).collect(),
        })
    }

    /* ---------------- 歌手 ---------------- */

    pub async fn artist_detail(&self, author_id: &str) -> Result<Artist> {
        let body = json!({ "author_id": author_id }).to_string();
        let v = self
            .call_json_tid(
                GATEWAY,
                "/kmr/v3/author",
                self.defaults(),
                Signing::Android,
                Some(&body),
                Some("openapi.kugou.com"),
                Some("36"),
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] artist_detail => {v}");
        }
        let d = nested(&v, "data");
        Ok(Artist {
            author_id: first_s(d, &["author_id"]),
            name: s(d, "author_name"),
            avatar: {
                let mut a = first_s(
                    d,
                    &["sizable_avatar", "avatar", "imgurl", "pic", "artist_avatar", "avatar_url"],
                );
                if a.is_empty() {
                    a = first_s(
                        &d["base"],
                        &["sizable_avatar", "avatar", "imgurl", "pic", "artist_avatar", "avatar_url"],
                    );
                }
                a
            },
            fans: num(d, "fansnums"),
            song_count: num(d, "song_count").max(0) as u32,
            album_count: num(d, "album_count").max(0) as u32,
            intro: s(d, "intro"),
        })
    }

    /// `sort`：hot 最热 / new 最新。
    pub async fn artist_songs(
        &self,
        author_id: &str,
        page: u32,
        pagesize: u32,
        sort: &str,
    ) -> Result<SongPage> {
        let ts = now_secs();
        let body = json!({
            "appid": crate::config::APPID,
            "clientver": crate::config::CLIENTVER,
            "mid": self.device.mid,
            "clienttime": ts,
            "key": sign_params_key(&ts.to_string()),
            "author_id": author_id,
            "pagesize": pagesize.clamp(1, 100),
            "page": page.max(1),
            "sort": if sort == "hot" { 1 } else { 2 },
            "area_code": "all",
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("plat".into(), "1".into()));
        let params = crate::device::merge(self.defaults(), extra);
        let v = self
            .call_json_tid(
                OPENAPI,
                "/kmr/v1/audio_group/author",
                params,
                Signing::Android,
                Some(&body),
                Some("openapi.kugou.com"),
                Some("220"),
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] artist_songs => {v}");
        }
        let list = v
            .get("data")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(SongPage {
            total: num(&v, "total").max(0) as u32,
            songs: list.iter().map(parse_artist_song).collect(),
        })
    }

    /* ---------------- 公开歌单 ---------------- */

    pub async fn public_playlist_detail(&self, gid: &str) -> Result<PublicPlaylist> {
        let body = json!({
            "data": [{ "global_collection_id": gid }],
            "userid": self.userid(),
            "token": self.token(),
        })
        .to_string();
        let v = self
            .call_json(
                GATEWAY,
                "/v3/get_list_info",
                self.defaults(),
                Signing::Android,
                Some(&body),
                Some("pubsongs.kugou.com"),
            )
            .await?;
        let d = v
            .get("data")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .ok_or_else(|| api_err(-404, "歌单不存在"))?;
        Ok(PublicPlaylist {
            global_collection_id: first_s(d, &["global_collection_id"]),
            name: s(d, "name"),
            cover: s(d, "pic"),
            creator: first_s(d, &["list_create_username", "nickname"]),
            count: num(d, "count").max(0) as u32,
            play_count: num(d, "play_count"),
            intro: s(d, "intro"),
            tags: s(d, "tags"),
        })
    }

    pub async fn public_playlist_songs(
        &self,
        gid: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<SongPage> {
        let size = pagesize.clamp(1, 100);
        let mut extra: Params = Vec::new();
        extra.push(("area_code".into(), "1".into()));
        extra.push(("begin_idx".into(), ((page.max(1) - 1) * size).to_string()));
        extra.push(("plat".into(), "1".into()));
        extra.push(("type".into(), "1".into()));
        extra.push(("mode".into(), "1".into()));
        extra.push(("personal_switch".into(), "1".into()));
        extra.push((
            "extend_fields".into(),
            "abtags,hot_cmt,popularization".into(),
        ));
        extra.push(("pagesize".into(), size.to_string()));
        extra.push(("global_collection_id".into(), gid.to_string()));
        let params = crate::device::merge(self.defaults(), extra);
        let v = self
            .call_json(
                GATEWAY,
                "/pubsongs/v2/get_other_list_file_nofilt",
                params,
                Signing::Android,
                None,
                None,
            )
            .await?;
        if self.debug {
            crate::debugln!("[kugou] playlist_songs => {v}");
        }
        let data = nested(&v, "data");
        let list = data
            .get("songs")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(SongPage {
            total: num(data, "count").max(0) as u32,
            songs: list.iter().map(parse_playlist_song).collect(),
        })
    }

    /* ---------------- 分类搜索 ---------------- */

    async fn search_list(
        &self,
        kind: &str,
        keyword: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<Value> {
        let mut extra: Params = Vec::new();
        extra.push(("albumhide".into(), "0".into()));
        extra.push(("iscorrection".into(), "1".into()));
        extra.push(("keyword".into(), keyword.to_string()));
        extra.push(("nocollect".into(), "0".into()));
        extra.push(("page".into(), page.max(1).to_string()));
        extra.push(("pagesize".into(), pagesize.clamp(1, 50).to_string()));
        extra.push(("platform".into(), "AndroidFilter".into()));
        if kind == "album" {
            extra.push(("category".into(), "1".into()));
            extra.push(("sorttype".into(), "0".into()));
            extra.push(("searchsong".into(), "0".into()));
        }
        let params = crate::device::merge(self.defaults(), extra);
        self.call_json(
            GATEWAY,
            &format!("/v1/search/{kind}"),
            params,
            Signing::Android,
            None,
            Some("complexsearch.kugou.com"),
        )
        .await
    }

    pub async fn search_artists(
        &self,
        keyword: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<ArtistPage> {
        let v = self.search_list("author", keyword, page, pagesize).await?;
        let data = nested(&v, "data");
        let list = data
            .get("lists")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(ArtistPage {
            total: num(data, "total").max(0) as u32,
            items: list
                .iter()
                .map(|a| artist_from(a, "AuthorId", "AuthorName", "Avatar"))
                .collect(),
        })
    }

    pub async fn search_playlists(
        &self,
        keyword: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<PlaylistPage> {
        let v = self.search_list("special", keyword, page, pagesize).await?;
        let data = nested(&v, "data");
        let list = data
            .get("lists")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(PlaylistPage {
            total: num(data, "total").max(0) as u32,
            items: list
                .iter()
                .map(|p| PublicPlaylist {
                    global_collection_id: first_s(p, &["gid", "global_collection_id"]),
                    name: first_s(p, &["specialname", "name"]),
                    cover: s(p, "img"),
                    creator: s(p, "nickname"),
                    count: num(p, "song_count").max(0) as u32,
                    play_count: num(p, "play_count"),
                    intro: s(p, "intro"),
                    tags: s(p, "tag_str"),
                })
                .collect(),
        })
    }

    pub async fn search_albums(
        &self,
        keyword: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<AlbumPage> {
        let v = self.search_list("album", keyword, page, pagesize).await?;
        let data = nested(&v, "data");
        let list = data
            .get("lists")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(AlbumPage {
            total: num(data, "total").max(0) as u32,
            items: list
                .iter()
                .map(|a| Album {
                    album_id: id_text(a, "albumid"),
                    name: s(a, "albumname"),
                    artist: s(a, "singer"),
                    cover: s(a, "img"),
                    publish_date: s(a, "publish_time"),
                    song_count: num(a, "songcount").max(0) as u32,
                    intro: s(a, "intro"),
                })
                .collect(),
        })
    }

    pub async fn search_mvs(&self, keyword: &str, page: u32, pagesize: u32) -> Result<MvPage> {
        let v = self.search_list("mv", keyword, page, pagesize).await?;
        let data = nested(&v, "data");
        let list = data
            .get("lists")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(MvPage {
            total: num(data, "total").max(0) as u32,
            items: list
                .iter()
                .map(|m| Mv {
                    mv_id: id_text(m, "MvID"),
                    name: s(m, "MvName"),
                    artist: s(m, "SingerName"),
                    mv_hash: s(m, "MvHash"),
                    cover: mv_pic(&s(m, "MvHash")),
                    duration_sec: num(m, "Duration").max(0) as u32,
                    audio_hash: s(m, "FileHash"),
                    album_audio_id: s(m, "MixSongID"),
                })
                .collect(),
        })
    }

    /* ---------------- 热搜 / 联想 / MV ---------------- */

    pub async fn hot_search(&self) -> Result<Vec<String>> {
        let mut extra: Params = Vec::new();
        extra.push(("navid".into(), "1".into()));
        extra.push(("plat".into(), "2".into()));
        let params = crate::device::merge(self.defaults(), extra);
        let v = self
            .call_json(
                GATEWAY,
                "/api/v3/search/hot_tab",
                params,
                Signing::Android,
                None,
                Some("msearch.kugou.com"),
            )
            .await?;
        let mut out = Vec::new();
        if let Some(lists) = v
            .get("data")
            .and_then(|d| d.get("list"))
            .and_then(|x| x.as_array())
        {
            for group in lists {
                if let Some(words) = group.get("keywords").and_then(|x| x.as_array()) {
                    for w in words {
                        let kw = s(w, "keyword");
                        if !kw.is_empty() && !out.contains(&kw) {
                            out.push(kw);
                        }
                    }
                }
            }
        }
        out.truncate(20);
        Ok(out)
    }

    pub async fn search_suggest(&self, keyword: &str) -> Result<Vec<String>> {
        let mut extra: Params = Vec::new();
        extra.push(("keyword".into(), keyword.to_string()));
        extra.push(("AlbumTipCount".into(), "5".into()));
        extra.push(("CorrectTipCount".into(), "5".into()));
        extra.push(("MVTipCount".into(), "5".into()));
        extra.push(("MusicTipCount".into(), "10".into()));
        extra.push(("radiotip".into(), "1".into()));
        let params = crate::device::merge(self.defaults(), extra);
        let v = self
            .call_json(
                GATEWAY,
                "/v2/getSearchTip",
                params,
                Signing::Android,
                None,
                Some("searchtip.kugou.com"),
            )
            .await?;
        let mut out = Vec::new();
        if let Some(groups) = v.get("data").and_then(|x| x.as_array()) {
            for g in groups {
                if let Some(items) = g.get("RecordDatas").and_then(|x| x.as_array()) {
                    for item in items {
                        let hint = s(item, "HintInfo");
                        if !hint.is_empty() && !out.contains(&hint) {
                            out.push(hint);
                        }
                    }
                }
            }
        }
        out.truncate(10);
        Ok(out)
    }

    pub async fn mv_url(&self, mv_hash: &str) -> Result<Option<String>> {
        let hash_lc = mv_hash.to_lowercase();
        let mut extra: Params = Vec::new();
        extra.push(("backupdomain".into(), "1".into()));
        extra.push(("cmd".into(), "123".into()));
        extra.push(("ext".into(), "mp4".into()));
        extra.push(("ismp3".into(), "0".into()));
        extra.push(("hash".into(), hash_lc.clone()));
        extra.push(("pid".into(), "1".into()));
        extra.push(("type".into(), "1".into()));
        let mut params = crate::device::merge(self.defaults(), extra);
        params.push((
            "key".into(),
            sign_key_default(&hash_lc, &self.device.mid, self.userid()),
        ));
        let v = self
            .call_json(
                GATEWAY,
                "/v2/interface/index",
                params,
                Signing::Android,
                None,
                Some("trackermv.kugou.com"),
            )
            .await?;
        let data = nested(&v, "data");
        let item = data
            .get(&hash_lc)
            .or_else(|| data.as_object().and_then(|o| o.values().next()));
        Ok(item
            .and_then(|x| x.get("downurl"))
            .and_then(|x| x.as_str())
            .filter(|s| s.starts_with("http"))
            .map(|s| s.to_string()))
    }
}

/// 云歌单的 `UserList` 在这里也 re-export 一下，避免调用方同时 use 两个模块。
pub type AccountList = UserList;

#[allow(dead_code)]
fn _unused(e: Error) -> Value {
    let _ = e;
    json!(null)
}
