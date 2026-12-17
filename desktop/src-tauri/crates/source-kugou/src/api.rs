//! 酷狗概念版接口实现。
//!
//! 只覆盖 AudiGo 需要的部分：设备注册、扫码登录、播放地址、歌词、搜索、每日畅听 VIP。

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{
    APPID, CLIENTVER, GATEWAY, LOGIN_BASE, LYRIC_BASE, SONG_URL_PAGE_ID, SONG_URL_PID,
    SONG_URL_PPAGE_ID, SRCAPPID, USER_BASE, V3_BASE,
};
use crate::crypto::{
    decode_krc, playlist_aes_decrypt, playlist_aes_encrypt, rsa_pkcs1_hex, rsa_raw_hex,
};
use crate::device::{merge, now_secs, set, Params};
use crate::error::{api_err, Error, Result};
use crate::http::{Client, RequestBody, Signing};
use crate::sign::sign_key_default;

/// 音质。默认按 `flac → 320 → 128` 逐级降级，最高优先。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Flac,
    K320,
    K128,
}

impl Quality {
    pub fn as_str(self) -> &'static str {
        match self {
            Quality::Flac => "flac",
            Quality::K320 => "320",
            Quality::K128 => "128",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Flac => "无损",
            Quality::K320 => "320K",
            Quality::K128 => "128K",
        }
    }

    /// 默认音质链：最高优先。
    pub fn chain() -> [Quality; 3] {
        [Quality::Flac, Quality::K320, Quality::K128]
    }

    /// 按用户设置取优先级，取不到再向下降级。
    /// `flac`：无损 → 320 → 128；`320`：320 → 128；`128`：只取 128。
    pub fn chain_for(preferred: &str) -> &'static [Quality] {
        const FLAC: [Quality; 3] = [Quality::Flac, Quality::K320, Quality::K128];
        const K320: [Quality; 2] = [Quality::K320, Quality::K128];
        const K128: [Quality; 1] = [Quality::K128];
        match preferred {
            "128" => &K128,
            "320" => &K320,
            _ => &FLAC,
        }
    }

    /// 由接口返回的码率/格式反推真实音质（用于缓存命名）。
    pub fn detect(ext: &str, bitrate: u32) -> Quality {
        if ext.eq_ignore_ascii_case("flac") || bitrate > 500_000 {
            Quality::Flac
        } else if bitrate > 192_000 {
            Quality::K320
        } else {
            Quality::K128
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayUrl {
    pub url: String,
    pub quality: Quality,
    pub bitrate: u32,
    pub ext: String,
    pub size: u64,
    pub duration_sec: u32,
    /// 试听片段（版权受限时酷狗只放行 60 秒）
    pub trial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchSong {
    pub title: String,
    pub artist: String,
    /// 歌手页跳转用，可能为空
    #[serde(default)]
    pub artist_id: String,
    pub album: String,
    /// 专辑页跳转用，可能为空
    #[serde(default)]
    pub album_id: String,
    pub hash: String,
    pub album_audio_id: String,
    pub duration_sec: u32,
    pub pay_type: i64,
    pub privilege: i64,
    pub heat: i64,
    pub cover: String,
}

/// 榜单（发现页用）。`cover` 仍是带 `{size}` 的模板，取值在 IPC 层替换。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rank {
    pub rank_id: i64,
    pub name: String,
    pub cover: String,
    pub update: String,
    pub intro: String,
    pub play_times: i64,
}

/// 榜单歌曲分页：`total` 是榜单总曲目数，前端据此决定还要不要「加载更多」
#[derive(Debug, Clone, Default)]
pub struct RankSongs {
    pub total: u32,
    pub songs: Vec<SearchSong>,
}

/// 账号云歌单
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserList {
    pub list_id: String,
    pub name: String,
    pub cover: String,
    pub count: u32,
    pub is_default: bool,
}

/// 歌单里的一首歌（`file_id` 只在删歌时用）
#[derive(Debug, Clone)]
pub struct ListSong {
    pub file_id: String,
    pub song: SearchSong,
}

#[derive(Debug, Clone, Default)]
pub struct ListSongs {
    pub total: u32,
    pub songs: Vec<ListSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrState {
    pub status: i64,
    pub token: Option<String>,
    pub userid: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VipClaim {
    pub status: i64,
    pub remain_vip_hour: i64,
    pub remain: i64,
    pub done: i64,
    pub total: i64,
    pub award_vip_hour: i64,
}

impl Client {
    // ─────────────────────────── 设备注册 ───────────────────────────

    /// 注册设备，拿到并写入 `dfid`。**所有播放地址请求前必须先做这一步。**
    pub async fn register_device(&mut self) -> Result<String> {
        let userid = self.userid();
        let token = self.token().to_string();

        let payload = RegisterPayload::new(&self.device.api_guid());
        let payload_json = serde_json::to_string(&payload)
            .map_err(|e| Error::Json(format!("序列化设备信息失败: {e}")))?;
        let (aes_key, aes_body) = playlist_aes_encrypt(&payload_json);

        let p_plain = serde_json::json!({
            "aes": aes_key,
            "uid": userid,
            "token": token,
        })
        .to_string();
        let p = rsa_pkcs1_hex(p_plain.as_bytes())?;

        let mut extra: Params = Vec::new();
        extra.push(("part".into(), "1".into()));
        extra.push(("platid".into(), "1".into()));
        extra.push(("p".into(), p));
        let params = merge(self.defaults(), extra);

        let (_, bytes, cookies) = self
            .execute(
                USER_BASE,
                "/risk/v3/r_register_dev",
                params,
                Signing::Android,
                Some(RequestBody::Text(&aes_body)),
                None,
                Some("application/x-www-form-urlencoded"),
                None,
                &[],
            )
            .await?;

        // 响应是二进制密文（arraybuffer），要先 base64 再 AES 解密
        let text = B64.encode(&bytes);
        let json: Value = match playlist_aes_decrypt(&aes_key, &text) {
            Ok(plain) => serde_json::from_str(&plain)
                .map_err(|e| Error::Json(format!("设备注册响应解析失败: {e}；{plain}")))?,
            Err(e) => {
                return Err(Error::Crypto(format!(
                    "设备注册响应解密失败: {e}；原始 {} 字节",
                    bytes.len()
                )))
            }
        };

        // 正常走 body 的 data.dfid；上游偶尔只下发 Set-Cookie，补一层兜底
        let from_body = json
            .get("data")
            .and_then(|d| d.get("dfid"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty() && *s != "undefined")
            .map(|s| s.to_string());
        let from_cookie = cookies.iter().find_map(|c| {
            c.split(';')
                .map(str::trim)
                .find_map(|kv| kv.strip_prefix("dfid=").map(|v| v.to_string()))
                .filter(|v| !v.is_empty() && v != "undefined")
        });

        let dfid = from_body.or(from_cookie).ok_or_else(|| {
            api_err(
                -2,
                format!("设备校验未下发 dfid（可能触发频率限制），响应: {json}"),
            )
        })?;

        self.device.dfid = dfid.clone();
        Ok(dfid)
    }

    pub fn has_device_id(&self) -> bool {
        !self.device.dfid.is_empty()
    }

    // ─────────────────────────── 扫码登录 ───────────────────────────

    pub async fn qr_key(&self) -> Result<String> {
        let mut extra: Params = Vec::new();
        extra.push(("appid".into(), "1001".into()));
        extra.push(("type".into(), "1".into()));
        extra.push(("plat".into(), "4".into()));
        extra.push((
            "qrcode_txt".into(),
            format!("https://h5.kugou.com/apps/loginQRCode/html/index.html?appid={APPID}&"),
        ));
        extra.push(("srcappid".into(), SRCAPPID.to_string()));
        let params = merge(self.defaults(), extra);

        let v = self
            .call_json(LOGIN_BASE, "/v2/qrcode", params, Signing::Web, None, None)
            .await?;
        v.get("data")
            .and_then(|d| d.get("qrcode"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| api_err(-1, format!("未取到二维码 key: {v}")))
    }

    /// 二维码内容（前端用 qrcode 库渲染成图片即可）。
    pub fn qr_content(key: &str) -> String {
        format!("https://h5.kugou.com/apps/loginQRCode/html/index.html?qrcode={key}")
    }

    /// 轮询扫码状态：0 过期 / 1 待扫码 / 2 待确认 / 4 成功。
    pub async fn qr_check(&self, key: &str) -> Result<QrState> {
        let mut extra: Params = Vec::new();
        extra.push(("plat".into(), "4".into()));
        extra.push(("appid".into(), APPID.to_string()));
        extra.push(("srcappid".into(), SRCAPPID.to_string()));
        extra.push(("qrcode".into(), key.to_string()));
        extra.push(("dev".into(), self.device.dev.clone()));
        let params = merge(self.defaults(), extra);

        let v = self
            .call_json(
                LOGIN_BASE,
                "/v2/get_userinfo_qrcode",
                params,
                Signing::Web,
                None,
                None,
            )
            .await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let status = data.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
        let token = data
            .get("token")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        // userid 上游有时给数字、有时给字符串，两种都要吃
        let userid = data
            .get("userid")
            .map(|x| match x {
                Value::String(s) => s.parse::<u64>().unwrap_or(0),
                other => other.as_u64().unwrap_or(0),
            })
            .unwrap_or(0);
        Ok(QrState {
            status,
            token,
            userid,
        })
    }

    /// 登录成功后写入凭据。
    pub fn login(&mut self, token: impl Into<String>, userid: u64) {
        self.auth = Some(crate::device::Auth {
            token: token.into(),
            userid,
            nickname: String::new(),
        });
    }

    /// 账号信息（昵称、头像）。
    pub async fn user_detail(&self) -> Result<(String, String, u64)> {
        if self.token().is_empty() {
            return Err(api_err(401, "未登录"));
        }
        let ts = now_secs();
        let plain = serde_json::json!({
            "token": self.token(),
            "clienttime": ts,
        })
        .to_string();
        let p = rsa_raw_hex(plain.as_bytes())?.to_uppercase();

        #[derive(Serialize)]
        struct Body<'a> {
            visit_time: i64,
            usertype: i32,
            p: &'a str,
            userid: u64,
        }
        let body = serde_json::to_string(&Body {
            visit_time: ts,
            usertype: 1,
            p: &p,
            userid: self.userid(),
        })
        .map_err(|e| Error::Json(format!("序列化失败: {e}")))?;

        let mut extra: Params = Vec::new();
        extra.push(("plat".into(), "1".into()));
        let params = merge(self.defaults(), extra);

        let v = self
            .call_json(
                GATEWAY,
                "/v3/get_my_info",
                params,
                Signing::Android,
                Some(&body),
                Some("usercenter.kugou.com"),
            )
            .await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let nickname = data
            .get("nickname")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let pic = data
            .get("pic")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let userid = data
            .get("userid")
            .map(|x| match x {
                Value::String(s) => s.parse::<u64>().unwrap_or(0),
                other => other.as_u64().unwrap_or(0),
            })
            .unwrap_or(0);
        Ok((nickname, pic, userid))
    }

    // ─────────────────────────── 每日畅听 VIP ───────────────────────────

    /// 领取一次（3 小时）。返回剩余额度与当前累计小时数。
    pub async fn claim_youth_vip(&self) -> Result<VipClaim> {
        if self.token().is_empty() {
            return Err(api_err(401, "未登录"));
        }
        let now_ms = now_secs() * 1000;
        #[derive(Serialize)]
        struct Body {
            ad_id: u64,
            play_end: i64,
            play_start: i64,
        }
        let body = serde_json::to_string(&Body {
            ad_id: 12_307_537_187,
            play_end: now_ms,
            play_start: now_ms - 30_000,
        })
        .map_err(|e| Error::Json(format!("序列化失败: {e}")))?;

        let v = self
            .call_json(
                GATEWAY,
                "/youth/v1/ad/play_report",
                self.defaults(),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;

        let status = v.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
        if status != 1 {
            return Err(api_err(
                v.get("error_code")
                    .and_then(|x| x.as_i64())
                    .unwrap_or(status),
                v.get("error")
                    .and_then(|x| x.as_str())
                    .unwrap_or("领取失败"),
            ));
        }
        let d = v.get("data").cloned().unwrap_or(Value::Null);
        let num = |k: &str| d.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
        Ok(VipClaim {
            status,
            remain_vip_hour: num("remain_vip_hour"),
            remain: num("remain"),
            done: num("done"),
            total: num("total"),
            award_vip_hour: num("award_vip_hour"),
        })
    }

    // ─────────────────────────── 播放地址 ───────────────────────────

    /// 指定音质取地址；无权限/无该音质返回 `None`。
    ///
    /// 部分歌曲（尤其 Live 版）搜索结果里的 hash 与 album_audio_id 组合无效，
    /// 酷狗返回 `illegal hash or album_audio_id`，此时降级为仅 hash 取直链。
    pub async fn song_url(
        &self,
        hash: &str,
        album_audio_id: &str,
        quality: Quality,
    ) -> Result<Option<PlayUrl>> {
        let (found, illegal) = self
            .song_url_once(hash, Some(album_audio_id), quality, true, false)
            .await?;
        if found.is_some() || !illegal {
            return Ok(found);
        }
        let (found2, _) = self
            .song_url_once(hash, None, quality, true, false)
            .await?;
        Ok(found2)
    }

    async fn song_url_once(
        &self,
        hash: &str,
        album_audio_id: Option<&str>,
        quality: Quality,
        allow_trial: bool,
        is_free_part: bool,
    ) -> Result<(Option<PlayUrl>, bool)> {
        let mut extra: Params = Vec::new();
        let hash_lc = hash.to_lowercase();
        extra.push(("album_id".into(), "0".into()));
        extra.push(("area_code".into(), "1".into()));
        extra.push(("hash".into(), hash_lc.clone()));
        extra.push(("ssa_flag".into(), "is_fromtrack".into()));
        extra.push(("version".into(), "11430".into()));
        extra.push(("page_id".into(), SONG_URL_PAGE_ID.into()));
        extra.push(("quality".into(), quality.as_str().into()));
        if let Some(aid) = album_audio_id {
            extra.push(("album_audio_id".into(), aid.to_string()));
        }
        extra.push(("behavior".into(), "play".into()));
        extra.push(("pid".into(), SONG_URL_PID.into()));
        extra.push(("cmd".into(), "26".into()));
        extra.push(("pidversion".into(), "3001".into()));
        extra.push(("IsFreePart".into(), if is_free_part { "1" } else { "0" }.into()));
        extra.push(("ppage_id".into(), SONG_URL_PPAGE_ID.into()));
        extra.push(("cdnBackup".into(), "1".into()));
        extra.push(("module".into(), String::new()));
        extra.push(("clientver".into(), "11430".into()));

        let mut params = merge(self.defaults(), extra);
        // 上游签 key 时 hash 已转小写，必须一致
        let key = sign_key_default(&hash_lc, &self.device.mid, self.userid());
        set(&mut params, "key", key);

        let v = self
            .call_json(
                GATEWAY,
                "/v5/url",
                params,
                Signing::Android,
                None,
                Some("trackercdn.kugou.com"),
            )
            .await?;

        if self.debug {
            crate::debugln!(
                "[kugou] /v5/url {quality_label} => {v}",
                quality_label = quality.label()
            );
        }

        let status = v.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
        if status != 1 {
            let illegal = v
                .get("error")
                .and_then(|x| x.as_str())
                .map(|s| s.contains("illegal"))
                .unwrap_or(false);
            // 版权受限（status=2）时酷狗会附带试听片段 hash_offset，
            // 用 offset_hash + IsFreePart=1 可以拿到 60 秒试听直链。
            // 片段的 duration 必须用 hash_offset 的实际区间（约 60s），
            // 否则前端会拿完整歌时长显示进度，播满片段就 EOF 伪装成"切歌"。
            if !illegal && allow_trial && status == 2 {
                let offset = v.get("hash_offset");
                let offset_hash = offset
                    .and_then(|h| h.get("offset_hash"))
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty());
                if let Some(offset_hash) = offset_hash {
                    let trial_start = offset
                        .and_then(|h| h.get("start_ms"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0);
                    let trial_end = offset
                        .and_then(|h| h.get("end_ms"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0);
                    let (trial, _) = Box::pin(self.song_url_once(
                        offset_hash,
                        album_audio_id,
                        quality,
                        false,
                        true,
                    ))
                    .await?;
                    if let Some(mut p) = trial {
                        let seg = trial_end.saturating_sub(trial_start);
                        if seg > 0 {
                            p.duration_sec = (seg / 1000) as u32;
                        }
                        p.trial = true;
                        crate::debugln!(
                            "[kugou] /v5/url {} 取到试听片段({}ms)",
                            quality.label(),
                            seg
                        );
                        return Ok((Some(p), false));
                    }
                }
            }
            crate::debugln!(
                "[kugou] /v5/url {} 失败: status={} illegal={} error={} resp={}",
                quality.label(),
                status,
                illegal,
                v.get("error")
                    .and_then(|x| x.as_str())
                    .unwrap_or(""),
                v
            );
            return Ok((None, illegal));
        }

        let url = match v.get("url") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|x| x.as_str())
                .find(|s| s.starts_with("http"))
                .unwrap_or("")
                .to_string(),
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        if url.is_empty() {
            crate::debugln!(
                "[kugou] /v5/url {} 无地址: resp={}",
                quality.label(),
                v
            );
            return Ok((None, false));
        }

        let bitrate = v.get("bitRate").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let ext = v
            .get("extName")
            .and_then(|x| x.as_str())
            .unwrap_or("mp3")
            .to_string();
        let size = v.get("fileSize").and_then(|x| x.as_u64()).unwrap_or(0);
        let duration_sec = v.get("timeLength").and_then(|x| x.as_u64()).unwrap_or(0) as u32;

        Ok((
            Some(PlayUrl {
                quality: Quality::detect(&ext, bitrate),
                url,
                bitrate,
                ext,
                size,
                duration_sec,
                trial: false,
            }),
            false,
        ))
    }

    /// 默认最高音质优先：flac → 320 → 128。
    pub async fn best_play_url(&self, hash: &str, album_audio_id: &str) -> Result<Option<PlayUrl>> {
        self.best_play_url_with(hash, album_audio_id, &Quality::chain())
            .await
    }

    pub async fn best_play_url_with(
        &self,
        hash: &str,
        album_audio_id: &str,
        chain: &[Quality],
    ) -> Result<Option<PlayUrl>> {
        for q in chain {
            if let Some(found) = self.song_url(hash, album_audio_id, *q).await? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    // ─────────────────────────── 歌词 ───────────────────────────

    /// 两跳取歌词：先搜歌词拿 id/accesskey，再下载 KRC 并解密。
    pub async fn lyric(
        &self,
        hash: &str,
        album_audio_id: &str,
        duration_ms: u64,
    ) -> Result<Option<String>> {
        // 第一跳：歌词搜索（上游该接口用 clearDefaultParams，不带默认参数）
        let mut search: Params = Vec::new();
        search.push(("album_audio_id".into(), album_audio_id.to_string()));
        search.push(("appid".into(), APPID.to_string()));
        search.push(("clientver".into(), CLIENTVER.to_string()));
        search.push(("duration".into(), duration_ms.to_string()));
        search.push(("hash".into(), hash.to_lowercase()));
        search.push(("keyword".into(), String::new()));
        search.push(("lrctxt".into(), "1".into()));
        search.push(("man".into(), "no".into()));

        let v = self
            .call_json(
                LYRIC_BASE,
                "/v1/search",
                search,
                Signing::Android,
                None,
                None,
            )
            .await?;
        let candidates = v
            .get("data")
            .and_then(|d| d.get("candidates"))
            .or_else(|| v.get("candidates"))
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();
        let first = match candidates.first() {
            Some(c) => c,
            None => return Ok(None),
        };
        let id = first
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let accesskey = first
            .get("accesskey")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if id.is_empty() || accesskey.is_empty() {
            return Ok(None);
        }

        // 第二跳：下载歌词
        let mut extra: Params = Vec::new();
        extra.push(("ver".into(), "1".into()));
        extra.push(("client".into(), "android".into()));
        extra.push(("id".into(), id));
        extra.push(("accesskey".into(), accesskey));
        extra.push(("fmt".into(), "krc".into()));
        extra.push(("charset".into(), "utf8".into()));
        let params = merge(self.defaults(), extra);

        let v = self
            .call_json(
                LYRIC_BASE,
                "/download",
                params,
                Signing::Android,
                None,
                None,
            )
            .await?;
        let content = v.get("content").and_then(|x| x.as_str()).unwrap_or("");
        if content.is_empty() {
            return Ok(None);
        }
        let contenttype = v.get("contenttype").and_then(|x| x.as_i64()).unwrap_or(0);
        let fmt = v.get("fmt").and_then(|x| x.as_str()).unwrap_or("krc");

        if fmt.eq_ignore_ascii_case("lrc") || contenttype != 0 {
            let plain = B64
                .decode(content)
                .map_err(|e| Error::Crypto(format!("歌词 base64 解码失败: {e}")))?;
            return Ok(Some(String::from_utf8_lossy(&plain).to_string()));
        }
        match decode_krc(content) {
            Ok(text) => Ok(Some(text)),
            Err(_) => Ok(None),
        }
    }

    // ─────────────────────────── 搜索 ───────────────────────────

    pub async fn search(
        &self,
        keywords: &str,
        page: u32,
        pagesize: u32,
    ) -> Result<Vec<SearchSong>> {
        let mut extra: Params = Vec::new();
        extra.push(("keyword".into(), keywords.to_string()));
        extra.push(("page".into(), page.to_string()));
        extra.push(("pagesize".into(), pagesize.to_string()));
        extra.push(("platform".into(), "AndroidFilter".into()));
        extra.push(("iscorrection".into(), "1".into()));
        extra.push(("privilegefilter".into(), "0".into()));
        extra.push(("area_code".into(), "1".into()));
        extra.push(("dopicfull".into(), "1".into()));
        extra.push(("clientver".into(), "201".into()));
        let params = merge(self.defaults(), extra);

        let v = self
            .call_json(
                GATEWAY,
                "/v2/search/song",
                params,
                Signing::Android,
                None,
                Some("complexsearch.kugou.com"),
            )
            .await?;

        let lists = v
            .get("data")
            .and_then(|d| d.get("lists"))
            .and_then(|l| l.as_array())
            .cloned()
            .unwrap_or_default();

        // 兼容两种形态：概念版是扁平数组，标准版是 lists[].songs
        let mut songs = Vec::new();
        for item in lists {
            if let Some(inner) = item.get("songs").and_then(|s| s.as_array()) {
                for s in inner {
                    songs.push(parse_song(s));
                }
            } else {
                songs.push(parse_song(&item));
            }
        }
        Ok(songs)
    }

    // ─────────────────────────── 榜单 ───────────────────────────

    /// 主榜单列表。走老的 v3 接口：不需要签名，21 个主榜，字段比 ocean 版少但够用。
    pub async fn rank_list(&self) -> Result<Vec<Rank>> {
        let v = self
            .http
            .get(format!("{V3_BASE}/api/v3/rank/list?plat=0&withsong=0"))
            .send()
            .await?
            .json::<Value>()
            .await?;

        let list = v
            .get("data")
            .and_then(|d| d.get("info"))
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(list
            .iter()
            .filter_map(|r| {
                let rank_id = r.get("rankid").and_then(|x| x.as_i64()).unwrap_or(0);
                if rank_id == 0 {
                    return None;
                }
                Some(Rank {
                    rank_id,
                    name: s_of(r, "rankname"),
                    cover: s_of(r, "imgurl"),
                    update: s_of(r, "update_frequency"),
                    intro: s_of(r, "intro"),
                    play_times: r.get("play_times").and_then(|x| x.as_i64()).unwrap_or(0),
                })
            })
            .collect())
    }

    /// 榜单里的歌。v3 的字段名和搜索不一样（`remark` 才是歌名、`hash` 是 128K 文件 hash）。
    pub async fn rank_songs(&self, rank_id: i64, page: u32, pagesize: u32) -> Result<RankSongs> {
        let url = format!(
            "{V3_BASE}/api/v3/rank/song?rankid={rank_id}&page={}&pagesize={}",
            page.max(1),
            pagesize.clamp(1, 100)
        );
        let v = self.http.get(url).send().await?.json::<Value>().await?;

        let list = v
            .get("data")
            .and_then(|d| d.get("info"))
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(RankSongs {
            total: v
                .get("data")
                .and_then(|d| d.get("total"))
                .and_then(|x| x.as_i64())
                .unwrap_or(0)
                .max(0) as u32,
            songs: list.iter().map(parse_v3_song).collect(),
        })
    }

    // ─────────────────────────── 账号收藏（我喜欢） ───────────────────────────

    fn require_login(&self) -> Result<()> {
        if self.auth.is_none() || self.token().is_empty() {
            return Err(api_err(-401, "需要先登录酷狗账号"));
        }
        Ok(())
    }

    /// 用户云歌单列表（`v7/get_all_list`），里面能找到「我喜欢」。
    pub async fn user_lists(&self) -> Result<Vec<UserList>> {
        self.require_login()?;
        let userid = self.userid();
        let body = serde_json::json!({
            "userid": userid,
            "token": self.token(),
            "total_ver": 979,
            "type": 2,
            "page": 1,
            "pagesize": 50,
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("plat".into(), "1".into()));
        extra.push(("userid".into(), userid.to_string()));
        extra.push(("token".into(), self.token().to_string()));
        let params = merge(self.defaults(), extra);
        let v = self
            .call_json(
                GATEWAY,
                "/v7/get_all_list",
                params,
                Signing::Android,
                Some(&body),
                Some("cloudlist.service.kugou.com"),
            )
            .await?;

        let list = v
            .get("data")
            .and_then(|d| d.get("info"))
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(list
            .iter()
            .filter_map(|r| {
                let list_id = id_of(r, &["listid", "list_create_listid", "list_id"]);
                if list_id.is_empty() || list_id == "0" {
                    return None;
                }
                Some(UserList {
                    name: first_s(r, &["name", "listname", "specialname"]),
                    cover: first_s(r, &["pic", "img", "imgurl", "sizable_cover"]),
                    count: first_i(r, &["count", "song_count", "m_count", "total"]).max(0) as u32,
                    is_default: first_i(r, &["is_default", "default"]) == 1,
                    list_id,
                })
            })
            .collect())
    }

    /// 「我喜欢」的歌单 id（名字优先，其次默认歌单）。
    pub async fn favorite_list_id(&self) -> Result<String> {
        let lists = self.user_lists().await?;
        lists
            .iter()
            .find(|l| l.name.contains("我喜欢"))
            .or_else(|| lists.iter().find(|l| l.is_default))
            .map(|l| l.list_id.clone())
            .ok_or_else(|| api_err(-404, "账号里没找到「我喜欢」歌单"))
    }

    /// 歌单里的歌（`v4/get_list_all_file`），带 `fileid`，删歌要用。
    pub async fn list_songs(&self, list_id: &str, page: u32, pagesize: u32) -> Result<ListSongs> {
        let v = self.list_songs_raw(list_id, page, pagesize).await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let list = data
            .get("info")
            .or_else(|| data.get("songs"))
            .or_else(|| data.get("list"))
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(ListSongs {
            total: first_i(&data, &["total", "count", "song_count"]).max(0) as u32,
            songs: list
                .iter()
                .map(|r| ListSong {
                    file_id: id_of(r, &["fileid", "file_id"]),
                    song: parse_list_song(r),
                })
                .collect(),
        })
    }

    /// 原始响应，排查字段用。
    pub async fn list_songs_raw(&self, list_id: &str, page: u32, pagesize: u32) -> Result<Value> {
        self.require_login()?;
        let body = serde_json::json!({
            "listid": list_id,
            "userid": self.userid(),
            "area_code": 1,
            "show_relate_goods": 0,
            "pagesize": pagesize.clamp(1, 100),
            "allplatform": 1,
            "show_cover": 1,
            "type": 0,
            "token": self.token(),
            "page": page.max(1),
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("plat".into(), "1".into()));
        extra.push(("userid".into(), self.userid().to_string()));
        extra.push(("token".into(), self.token().to_string()));
        self.call_json(
            GATEWAY,
            "/v4/get_list_all_file",
            merge(self.defaults(), extra),
            Signing::Android,
            Some(&body),
            Some("cloudlist.service.kugou.com"),
        )
        .await
    }

    /// 收藏一首歌到指定歌单（「我喜欢」就是普通云歌单，listid 不同而已）。
    /// 返回新条目的 `fileid`，取消收藏要用它。
    pub async fn add_song(&self, list_id: &str, song: &SearchSong) -> Result<Option<String>> {
        let v = self.add_song_raw(list_id, song).await?;
        check_ok(&v, "收藏失败")?;
        Ok(v.get("data")
            .and_then(|d| d.get("info"))
            .and_then(|i| i.as_array())
            .and_then(|a| a.first())
            .map(|x| id_of(x, &["fileid", "file_id"]))
            .filter(|s| !s.is_empty() && s != "0"))
    }

    pub async fn add_song_raw(&self, list_id: &str, song: &SearchSong) -> Result<Value> {
        self.require_login()?;
        let body = serde_json::json!({
            "userid": self.userid(),
            "token": self.token(),
            "listid": list_id,
            "list_ver": 0,
            "type": 0,
            "slow_upload": 1,
            "scene": "false;null",
            "data": [{
                "number": 1,
                "name": song.title,
                "hash": song.hash,
                "size": 0,
                "sort": 0,
                "timelen": song.duration_sec,
                "bitrate": 0,
                "album_id": 0,
                "mixsongid": song.album_audio_id.parse::<i64>().unwrap_or(0),
            }],
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("last_time".into(), now_secs().to_string()));
        extra.push(("last_area".into(), "gztx".into()));
        extra.push(("userid".into(), self.userid().to_string()));
        extra.push(("token".into(), self.token().to_string()));
        let v = self
            .call_json(
                GATEWAY,
                "/cloudlist.service/v6/add_song",
                merge(self.defaults(), extra),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;
        Ok(v)
    }

    /// 从歌单删歌（接口认 `fileid`，不认 hash）。
    pub async fn remove_song(&self, list_id: &str, file_id: &str) -> Result<()> {
        self.require_login()?;
        let body = serde_json::json!({
            "listid": list_id,
            "userid": self.userid(),
            "data": [{ "fileid": file_id.parse::<i64>().unwrap_or(0) }],
            "type": 0,
            "token": self.token(),
            "list_ver": 0,
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("last_time".into(), now_secs().to_string()));
        extra.push(("last_area".into(), "gztx".into()));
        extra.push(("userid".into(), self.userid().to_string()));
        extra.push(("token".into(), self.token().to_string()));
        let v = self
            .call_json(
                GATEWAY,
                "/v4/delete_songs",
                merge(self.defaults(), extra),
                Signing::Android,
                Some(&body),
                Some("cloudlist.service.kugou.com"),
            )
            .await?;
        check_ok(&v, "取消收藏失败")?;
        Ok(())
    }

    /// 新建云歌单，返回新歌单 id。
    pub async fn create_list(&self, name: &str) -> Result<String> {
        self.require_login()?;
        let userid = self.userid();
        let body = serde_json::json!({
            "userid": userid,
            "token": self.token(),
            "total_ver": 0,
            "name": name,
            "type": 0,
            "source": 1,
            "is_pri": 0,
            "list_create_userid": userid,
            "list_create_listid": 0,
            "list_create_gid": "",
            "from_shupinmv": 0,
        })
        .to_string();
        let mut extra: Params = Vec::new();
        extra.push(("last_time".into(), now_secs().to_string()));
        extra.push(("last_area".into(), "gztx".into()));
        extra.push(("userid".into(), userid.to_string()));
        extra.push(("token".into(), self.token().to_string()));
        let v = self
            .call_json(
                GATEWAY,
                "/cloudlist.service/v5/add_list",
                merge(self.defaults(), extra),
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;
        check_ok(&v, "新建歌单失败")?;

        let created = v
            .get("data")
            .and_then(|d| d.get("info"))
            .and_then(|i| i.as_array())
            .and_then(|a| a.first())
            .map(|x| id_of(x, &["listid", "list_create_listid", "list_id"]))
            .filter(|s| !s.is_empty() && s != "0");
        if let Some(id) = created {
            return Ok(id);
        }

        // 有些账号的 add_list 不回 info，再从列表里按名字找最新一个。
        let lists = self.user_lists().await?;
        lists
            .iter()
            .rev()
            .find(|l| l.name == name)
            .map(|l| l.list_id.clone())
            .ok_or_else(|| api_err(-1, "歌单已提交，但没有从账号列表里找到它"))
    }

    /// 重命名云歌单。`/v1/modify_list` 走 cloudlist 加密协议。
    pub async fn rename_list(&self, list_id: &str, name: &str) -> Result<()> {
        self.require_login()?;
        let payload = serde_json::json!({
            "total_ver": 0,
            "listid": list_id.parse::<i64>().unwrap_or(0),
            "type": 0,
            "sort": 0,
            "tags": "",
            "intro": "",
            "name": name,
        })
        .to_string();
        let (aes_key, aes_b64) = playlist_aes_encrypt(&payload);
        let cipher = B64
            .decode(&aes_b64)
            .map_err(|e| Error::Crypto(format!("加密歌单请求失败: {e}")))?;
        let p_plain = serde_json::json!({
            "aes": aes_key,
            "uid": self.userid(),
            "token": self.token(),
        })
        .to_string();
        let p = rsa_pkcs1_hex(p_plain.as_bytes())?.to_uppercase();
        let clienttime = now_secs();
        let mut extra: Params = Vec::new();
        extra.push(("clienttime".into(), clienttime.to_string()));
        extra.push((
            "key".into(),
            crate::sign::sign_params_key(&clienttime.to_string()),
        ));
        extra.push(("p".into(), p));
        extra.push(("last_area".into(), "gztx".into()));
        extra.push(("last_time".into(), clienttime.to_string()));
        let (_, bytes, _) = self
            .execute(
                GATEWAY,
                "/v1/modify_list",
                merge(self.defaults(), extra),
                Signing::None,
                Some(RequestBody::Bytes(&cipher)),
                Some("cloudlist.service.kugou.com"),
                Some("application/json;charset=utf-8"),
                None,
                &[],
            )
            .await?;
        let text = B64.encode(&bytes);
        let plain = playlist_aes_decrypt(&aes_key, &text)?;
        let v: Value = serde_json::from_str(&plain)
            .map_err(|e| Error::Json(format!("重命名响应解析失败: {e}；{plain}")))?;
        check_ok(&v, "重命名歌单失败")
    }

    /// 删除云歌单。`/v2/delete_list` 使用 playlist AES + RSA p。
    pub async fn delete_list(&self, list_id: &str) -> Result<()> {
        self.require_login()?;
        let payload = serde_json::json!({
            "listid": list_id.parse::<i64>().unwrap_or(0),
            "total_ver": 0,
            "type": 1,
        })
        .to_string();
        let (aes_key, aes_b64) = playlist_aes_encrypt(&payload);
        let p_plain = serde_json::json!({
            "aes": aes_key,
            "uid": self.userid(),
            "token": self.token(),
        })
        .to_string();
        let p = rsa_pkcs1_hex(p_plain.as_bytes())?.to_uppercase();
        let clienttime = now_secs();
        let mut extra: Params = Vec::new();
        extra.push(("clienttime".into(), clienttime.to_string()));
        extra.push((
            "key".into(),
            crate::sign::sign_params_key(&clienttime.to_string()),
        ));
        extra.push(("p".into(), p));
        extra.push(("last_area".into(), "gztx".into()));
        extra.push(("last_time".into(), clienttime.to_string()));
        let (_, bytes, _) = self
            .execute(
                GATEWAY,
                "/v2/delete_list",
                merge(self.defaults(), extra),
                Signing::Android,
                Some(RequestBody::Text(&aes_b64)),
                Some("cloudlist.service.kugou.com"),
                Some("application/json;charset=utf-8"),
                None,
                &[],
            )
            .await?;
        let text = B64.encode(&bytes);
        let plain = playlist_aes_decrypt(&aes_key, &text)?;
        let v: Value = serde_json::from_str(&plain)
            .map_err(|e| Error::Json(format!("删除响应解析失败: {e}；{plain}")))?;
        check_ok(&v, "删除歌单失败")
    }
}

fn check_ok(v: &Value, action: &str) -> Result<()> {
    let status = v.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
    let code = v.get("error_code").and_then(|x| x.as_i64()).unwrap_or(0);
    if status == 1 || (status == 0 && code == 0 && v.get("error").is_none()) {
        return Ok(());
    }
    Err(api_err(
        code,
        format!("{action}: {}", first_s(v, &["error", "msg", "message"])),
    ))
}

fn id_of(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(x) = v.get(*k) {
            return match x {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => String::new(),
            };
        }
    }
    String::new()
}

fn first_s(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        let s = s_of(v, k);
        if !s.is_empty() && s != "0" {
            return s;
        }
    }
    String::new()
}

fn first_i(v: &Value, keys: &[&str]) -> i64 {
    for k in keys {
        if let Some(x) = v.get(*k).and_then(|x| x.as_i64()) {
            return x;
        }
    }
    0
}

fn s_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn id_text_of(v: &Value, k: &str) -> String {
    v.get(k)
        .map(|x| match x {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn parse_v3_song(v: &Value) -> SearchSong {
    // remark 在综艺/翻唱榜里常常是专辑名而不是歌名，只能兜底。
    let filename = s_of(v, "filename");
    let remark = s_of(v, "remark");
    let songname = s_of(v, "songname");
    let parts: Vec<&str> = filename.split(" - ").collect();
    let file_title = parts
        .get(1)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let file_album = parts
        .get(2)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let title = if !file_title.is_empty() {
        file_title
    } else if !remark.is_empty() {
        remark
    } else if !songname.is_empty() {
        songname
    } else {
        filename.clone()
    };

    let artist = v
        .get("authors")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("author_name"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let artist = if artist.is_empty() {
        parts
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    } else {
        artist
    };

    let cover = {
        let c = s_of(v, "album_sizable_cover");
        if c.is_empty() {
            v.get("trans_param")
                .map(|t| s_of(t, "union_cover"))
                .unwrap_or_default()
        } else {
            c
        }
    };

    let num = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
    let id_text = |k: &str| {
        v.get(k)
            .map(|x| match x {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    };

    SearchSong {
        title,
        artist,
        artist_id: v
            .get("authors")
            .and_then(|a| a.as_array())
            .and_then(|a| a.first())
            .map(|x| id_text_of(x, "author_id"))
            .unwrap_or_default(),
        album: {
            let a = s_of(v, "album_name");
            if a.is_empty() {
                file_album
            } else {
                a
            }
        },
        album_id: id_text("album_id"),
        hash: s_of(v, "hash"),
        album_audio_id: id_text("album_audio_id"),
        duration_sec: num("duration") as u32,
        pay_type: num("pay_type"),
        privilege: num("privilege"),
        heat: 0,
        cover,
    }
}

/// 云歌单条目：`name` 是「歌手 - 歌名.mp3」，歌手在 `singerinfo[]`，时长是毫秒。
fn parse_list_song(v: &Value) -> SearchSong {
    let raw_name = s_of(v, "name");
    let stem = raw_name
        .strip_suffix(".mp3")
        .or_else(|| raw_name.strip_suffix(".MP3"))
        .unwrap_or(&raw_name)
        .to_string();
    let parts: Vec<&str> = stem.split(" - ").collect();
    let file_title = parts
        .get(1)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let artist = v
        .get("singerinfo")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join("、")
        })
        .unwrap_or_default();
    let artist = if artist.is_empty() {
        parts
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    } else {
        artist
    };
    let album = v
        .get("albuminfo")
        .map(|a| s_of(a, "name"))
        .unwrap_or_default();
    let timelen = v.get("timelen").and_then(|x| x.as_i64()).unwrap_or(0);
    SearchSong {
        title: if file_title.is_empty() {
            stem
        } else {
            file_title
        },
        artist,
        artist_id: v
            .get("singerinfo")
            .and_then(|a| a.as_array())
            .and_then(|a| a.first())
            .map(|x| id_text_of(x, "id"))
            .unwrap_or_default(),
        album,
        album_id: v
            .get("albuminfo")
            .map(|a| id_text_of(a, "id"))
            .unwrap_or_default(),
        hash: s_of(v, "hash"),
        album_audio_id: id_of(v, &["mixsongid", "album_audio_id"]),
        duration_sec: if timelen > 1000 {
            (timelen / 1000) as u32
        } else {
            timelen.max(0) as u32
        },
        pay_type: first_i(v, &["media_pay_type", "pay_type"]),
        privilege: first_i(v, &["media_privilege", "privilege"]),
        heat: 0,
        cover: first_s(v, &["cover", "album_sizable_cover"]),
    }
}

fn parse_song(v: &Value) -> SearchSong {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let s_or_num = |k: &str| {
        v.get(k)
            .map(|x| match x {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default()
    };
    let n = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
    let artist_id = v
        .get("SingerId")
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .map(|x| match x {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .or_else(|| {
            v.get("AuthorId")
                .map(|x| x.to_string().trim_matches('"').to_string())
        })
        .unwrap_or_default();
    SearchSong {
        title: s("SongName"),
        artist: s("SingerName"),
        artist_id,
        album: s("AlbumName"),
        album_id: s_or_num("AlbumID"),
        hash: s("FileHash"),
        album_audio_id: s_or_num("MixSongID"),
        duration_sec: n("Duration") as u32,
        pay_type: n("PayType"),
        privilege: n("Privilege"),
        heat: n("HeatLevel"),
        cover: s("Image"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterPayload {
    available_ram_size: u64,
    available_rom_size: u64,
    available_sd_size: u64,
    baseband_ver: String,
    battery_level: i32,
    battery_status: i32,
    brand: String,
    build_serial: String,
    device: String,
    imei: String,
    imsi: String,
    manufacturer: String,
    uuid: String,
    accelerometer: bool,
    accelerometer_value: String,
    gravity: bool,
    gravity_value: String,
    gyroscope: bool,
    gyroscope_value: String,
    light: bool,
    light_value: String,
    magnetic: bool,
    magnetic_value: String,
    orientation: bool,
    orientation_value: String,
    pressure: bool,
    pressure_value: String,
    #[serde(rename = "step_counter")]
    step_counter: bool,
    #[serde(rename = "step_counterValue")]
    step_counter_value: String,
    temperature: bool,
    temperature_value: String,
}

impl RegisterPayload {
    fn new(guid: &str) -> Self {
        Self {
            available_ram_size: 4_983_533_568,
            available_rom_size: 48_114_719,
            available_sd_size: 48_114_717,
            baseband_ver: String::new(),
            battery_level: 100,
            battery_status: 3,
            brand: "Redmi".into(),
            build_serial: "unknown".into(),
            device: "marble".into(),
            imei: guid.to_string(),
            imsi: String::new(),
            manufacturer: "Xiaomi".into(),
            uuid: guid.to_string(),
            accelerometer: false,
            accelerometer_value: String::new(),
            gravity: false,
            gravity_value: String::new(),
            gyroscope: false,
            gyroscope_value: String::new(),
            light: false,
            light_value: String::new(),
            magnetic: false,
            magnetic_value: String::new(),
            orientation: false,
            orientation_value: String::new(),
            pressure: false,
            pressure_value: String::new(),
            step_counter: false,
            step_counter_value: String::new(),
            temperature: false,
            temperature_value: String::new(),
        }
    }
}
