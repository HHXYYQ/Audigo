//! 酷狗概念版音源的 IPC 层。
//!
//! 只做三件事：把 `source-kugou` 的 Client 包成命令、把状态落到本机文件、
//! 把上游错误翻译成人话。所有网络与签名逻辑都在 `crates/source-kugou` 里。

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::State;

use audigo_core::model::LyricDoc;
use source_kugou::{Quality, State as KugouState};

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

/// 取歌词需要的三个值，按负数 id 存。
///
/// 桌面歌词是另一个窗口，它只有 `trackId`，拿不到整条 `Track`，
/// 所以歌词必须能「凭 id 反查」，不能只认 hash。
#[derive(Clone)]
pub struct OnlineMeta {
    pub hash: String,
    pub album_audio_id: String,
    pub duration_ms: i64,
    /// 收藏到云端时上游要歌名
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: String,
}

/// 本次会话的在线曲目元信息表。带访问顺序，超过上限淘汰最久未碰的条目，
/// 避免长时间使用后无限增长（重启后本来就是空的）。
pub(crate) struct Catalog {
    map: HashMap<i64, OnlineMeta>,
    order: VecDeque<i64>,
}

impl Catalog {
    const MAX: usize = 2000;

    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(crate) fn get(&self, id: &i64) -> Option<&OnlineMeta> {
        self.map.get(id)
    }

    pub(crate) fn insert(&mut self, id: i64, meta: OnlineMeta) {
        if self.map.insert(id, meta).is_none() {
            self.order.push_back(id);
        }
        while self.map.len() > Self::MAX {
            match self.order.pop_front() {
                Some(old) => {
                    self.map.remove(&old);
                }
                None => break,
            }
        }
    }
}

pub struct KugouStore {
    pub state: KugouState,
    pub path: PathBuf,
    /// 本次会话搜到过的在线曲目：id → 元信息
    pub catalog: Catalog,
    /// 账号「我喜欢」的 listid，第一次拿到后缓存
    pub favorite_list: Option<String>,
    /// hash → 云歌单里的 fileid，取消收藏要用
    pub favorite_files: HashMap<String, String>,
    /// 上次自动领取畅听失败的时间（unix 秒）：上游 30000 操作频繁时进入冷却
    pub last_vip_claim_fail: i64,
    /// 「我喜欢」全部 hash 的短时缓存：翻页最多 10 次，避免切页反复打接口
    pub favorite_hashes_cache: Vec<String>,
    pub favorite_hashes_at: i64,
}

impl KugouStore {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("kugou.json");
        let state = KugouState::load_or_create(&path);
        Self {
            state,
            path,
            catalog: Catalog::new(),
            favorite_list: None,
            favorite_files: HashMap::new(),
            last_vip_claim_fail: 0,
            favorite_hashes_cache: Vec::new(),
            favorite_hashes_at: 0,
        }
    }

    /// 把 client 上的设备/凭据变化写回并落盘。
    fn sync(&mut self, client: &source_kugou::Client) {
        self.state.device = client.device.clone();
        let _ = self.state.save(&self.path);
    }

    fn save(&self) {
        let _ = self.state.save(&self.path);
    }
}

pub struct KugouSlot(pub Mutex<KugouStore>);

/* ---------------- DTO ---------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KugouSession {
    logged_in: bool,
    nickname: String,
    user_id: u64,
    avatar_url: String,
    /// 畅听 VIP 到期时间（unix 秒），0 表示未知
    vip_until: i64,
    device_ready: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KugouLoginAccount {
    user_id: u64,
    nickname: String,
    avatar_url: String,
    username: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KugouLoginResult {
    need_account: bool,
    accounts: Vec<KugouLoginAccount>,
    session: Option<KugouSession>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KugouQr {
    key: String,
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KugouQrStatus {
    /// 0 过期 / 1 待扫码 / 2 待确认 / 4 成功
    status: i64,
    logged_in: bool,
    nickname: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineSong {
    /// 负数 id，和本地曲库的正数 id 不冲突
    id: i64,
    hash: String,
    album_audio_id: String,
    title: String,
    artist: String,
    artist_id: String,
    album: String,
    album_id: String,
    duration_ms: i64,
    cover_url: String,
    pay_type: i64,
    privilege: i64,
    heat: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayInfo {
    url: String,
    quality: String,
    ext: String,
    bitrate: u32,
    size: u64,
    duration_ms: i64,
    /// 版权受限只拿到试听片段（约 60 秒），前端据此标记并不写缓存
    trial: bool,
}

/// 稳定的负 id：同一首歌每次搜索结果 id 一致，播放高亮才不会错位。
pub(crate) fn online_id(hash: &str) -> i64 {
    let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
    for b in hash.bytes() {
        acc ^= b as u64;
        acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
    }
    -((acc % 9_000_000_000) as i64 + 1)
}

/// 把上游歌曲塞进统一 DTO，同时登记到 catalog（歌词、后续收藏都靠这张表反查）。
pub(crate) fn push_song(
    catalog: &mut Catalog,
    out: &mut Vec<OnlineSong>,
    s: source_kugou::SearchSong,
) {
    let id = online_id(&s.hash);
    let duration_ms = s.duration_sec as i64 * 1000;
    catalog.insert(
        id,
        OnlineMeta {
            hash: s.hash.clone(),
            album_audio_id: s.album_audio_id.clone(),
            duration_ms,
            title: s.title.clone(),
            artist: s.artist.clone(),
            album: s.album.clone(),
            cover_url: cover_url(&s.cover),
        },
    );
    out.push(OnlineSong {
        id,
        hash: s.hash,
        album_audio_id: s.album_audio_id,
        title: s.title,
        artist: s.artist,
        artist_id: s.artist_id,
        album: s.album,
        album_id: s.album_id,
        duration_ms,
        cover_url: cover_url(&s.cover),
        pay_type: s.pay_type,
        privilege: s.privilege,
        heat: s.heat,
    });
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 一轮把当天剩余的畅听次数领掉（每次 3 小时，间隔 1.5 秒）。
///
/// 注意：上游的 `remain_vip_hour` 是**今天还能领的额度**（等于 remain ×
/// award_vip_hour），不是会员到期时间；`award_vip_hour` 才是这次真正加上的时长。
async fn claim_vip_quota(
    client: &source_kugou::Client,
    max_calls: usize,
) -> Result<i64, String> {
    let mut award_hours = 0i64;

    for i in 0..max_calls.clamp(1, 8) {
        match client.claim_youth_vip().await {
            Ok(claim) => {
                let hours = claim.award_vip_hour.max(0);
                if hours <= 0 {
                    break;
                }
                award_hours += hours;
                if claim.remain <= 0 {
                    break;
                }
            }
            Err(e) => {
                if i == 0 {
                    return Err(e.to_string());
                }
                audigo_core::debugln!("[kugou] 畅听续领中断（已成功 {i} 次）: {e}");
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }

    Ok(award_hours)
}

/// 自动领取失败后的冷却时间：上游限频时继续重试只会一直 30000，还加重风控。
const VIP_CLAIM_COOLDOWN_SECS: i64 = 15 * 60;

/// 自动领取的统一入口：冷却期内直接跳过；失败时记录时间进入冷却。
/// 用户手动点「领取」走 kugou_claim_vip，不受冷却限制。
async fn claim_vip_auto(
    state: &AppState,
    client: &source_kugou::Client,
    max_calls: usize,
) -> Result<i64, String> {
    let cooling = state
        .kugou
        .0
        .lock()
        .map(|g| now_secs() - g.last_vip_claim_fail < VIP_CLAIM_COOLDOWN_SECS)
        .unwrap_or(false);
    if cooling {
        return Ok(0);
    }
    match claim_vip_quota(client, max_calls).await {
        Ok(hours) => {
            if hours > 0 {
                if let Ok(mut g) = state.kugou.0.lock() {
                    g.last_vip_claim_fail = 0;
                }
            }
            Ok(hours)
        }
        Err(e) => {
            if let Ok(mut g) = state.kugou.0.lock() {
                g.last_vip_claim_fail = now_secs();
            }
            Err(e)
        }
    }
}

/// 在现有到期时间上累加本次奖励；已过期就从现在重新起算。
fn add_vip_hours(state: &AppState, hours: i64) -> i64 {
    if hours <= 0 {
        return 0;
    }
    let now = now_secs();
    let Ok(mut g) = state.kugou.0.lock() else {
        return 0;
    };
    let base = g.state.vip_valid_until.max(now);
    let until = base + hours * 3600;
    g.state.vip_valid_until = until;
    g.save();
    until
}

/// 登录成功后顺手把当天的畅听时长领了。
///
/// 这是尽力而为：领取失败不影响登录，播放时 `kugou_song_url` 还会再兜底领一次。
/// 剩余不足 1 小时也续领，避免权益窗口期取不到直链。
async fn claim_vip_after_login(state: &AppState, client: &source_kugou::Client) -> i64 {
    let now = now_secs();
    let active = state
        .kugou
        .0
        .lock()
        .map(|g| g.state.vip_valid_until > now + 3600)
        .unwrap_or(false);
    if active {
        return 0;
    }

    match claim_vip_auto(state, client, 8).await {
        Ok(hours) if hours > 0 => {
            add_vip_hours(state, hours);
            hours
        }
        Ok(_) => 0,
        Err(e) => {
            audigo_core::debugln!("[kugou] 登录后自动领取畅听失败: {e}");
            0
        }
    }
}

/// 上游给的封面是带占位符的模板：`http://imge.kugou.com/stdmusic/{size}/...jpg`。
/// 两处都得处理：`{size}` 不换会 404；`http` 会被 WebView 按混合内容拦掉
/// （页面本身跑在 `http://tauri.localhost`，属于安全上下文），所以统一升到 https。
pub(crate) fn cover_url(raw: &str) -> String {
    let sized = raw.replace("{size}", "400");
    let rest = sized.strip_prefix("http://").unwrap_or(&sized);
    // 歌单封面在 c1/c2.kgimg.com 上，这个域名的证书链在 WebView2 里握手失败；
    // imge.kugou.com 是同一套 stdmusic 路径，换过去就能显示。
    if let Some((_, path)) = rest.split_once("kgimg.com") {
        if path.starts_with('/') {
            return format!("https://imge.kugou.com{path}");
        }
    }
    // 歌手头像在 singerimg 上，WebView2 里同样会证书失败；imge 同路径可正常出图。
    if let Some(path) = rest.strip_prefix("singerimg.kugou.com") {
        if path.starts_with('/') {
            return format!("https://imge.kugou.com{path}");
        }
    }
    match sized.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => sized,
    }
}

/* ---------------- 命令 ---------------- */

#[tauri::command]
pub async fn kugou_session(state: State<'_, AppState>) -> CmdResult<KugouSession> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };

    // 老版本登录态只有 token / 昵称，没有头像；顺手补一次并落盘。
    if snapshot.is_logged_in() && snapshot.avatar.is_empty() {
        if let Ok(client) = snapshot.client() {
            if let Ok((nickname, avatar, _)) = client.user_detail().await {
                let mut g = state.kugou.0.lock().map_err(err)?;
                if g.state.avatar.is_empty() {
                    g.state.avatar = avatar;
                    if g.state.nickname.is_empty() {
                        g.state.nickname = nickname;
                    }
                    g.sync(&client);
                }
            }
        }
    }

    let g = state.kugou.0.lock().map_err(err)?;
    let s = &g.state;
    Ok(KugouSession {
        logged_in: s.is_logged_in(),
        nickname: s.nickname.clone(),
        user_id: s.userid,
        avatar_url: cover_url(&s.avatar),
        vip_until: s.vip_valid_until,
        device_ready: !s.device.dfid.is_empty(),
    })
}

#[tauri::command]
pub async fn kugou_qr(state: State<'_, AppState>) -> CmdResult<KugouQr> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let key = client.qr_key().await.map_err(err)?;
    Ok(KugouQr {
        content: source_kugou::Client::qr_content(&key),
        key,
    })
}

#[tauri::command]
pub async fn kugou_qr_check(state: State<'_, AppState>, key: String) -> CmdResult<KugouQrStatus> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let mut client = snapshot.client().map_err(err)?;
    let st = client.qr_check(&key).await.map_err(err)?;

    if st.status != 4 {
        return Ok(KugouQrStatus {
            status: st.status,
            logged_in: snapshot.is_logged_in(),
            nickname: snapshot.nickname.clone(),
        });
    }

    let token = st
        .token
        .clone()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "扫码成功但没有拿到 token".to_string())?;
    client.login(token.clone(), st.userid);

    // 昵称、头像拿不到不影响登录；userid 缺失时用账号信息里的补上
    let (nickname, avatar, uid) = match client.user_detail().await {
        Ok((name, avatar, uid)) => (name, avatar, uid),
        Err(_) => (String::new(), String::new(), 0),
    };
    let userid = if st.userid != 0 { st.userid } else { uid };

    // 设备注册是尽力而为：登录后播放并不依赖 dfid
    if !client.has_device_id() {
        let _ = client.register_device().await;
    }

    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        if g.state.userid != userid {
            g.state.vip_valid_until = 0;
        }
        g.state.token = token;
        g.state.userid = userid;
        g.state.nickname = nickname.clone();
        g.state.avatar = avatar;
        g.sync(&client);
    }

    claim_vip_after_login(state.inner(), &client).await;

    Ok(KugouQrStatus {
        status: 4,
        logged_in: true,
        nickname,
    })
}

#[tauri::command]
pub async fn kugou_send_captcha(state: State<'_, AppState>, mobile: String) -> CmdResult<()> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    client.send_captcha(mobile.trim()).await.map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn kugou_login_cellphone(
    state: State<'_, AppState>,
    mobile: String,
    code: String,
    userid: Option<u64>,
) -> CmdResult<KugouLoginResult> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let mut client = snapshot.client().map_err(err)?;
    let auth = match client
        .login_cellphone(mobile.trim(), code.trim(), userid)
        .await
        .map_err(err)?
    {
        source_kugou::CellphoneLogin::LoggedIn(auth) => auth,
        source_kugou::CellphoneLogin::NeedAccount(accounts) => {
            return Ok(KugouLoginResult {
                need_account: true,
                accounts: accounts
                    .into_iter()
                    .map(|a| KugouLoginAccount {
                        user_id: a.userid,
                        nickname: a.nickname,
                        avatar_url: cover_url(&a.avatar),
                        username: a.username,
                    })
                    .collect(),
                session: None,
            });
        }
    };

    let (nickname, avatar) = match client.user_detail().await {
        Ok((name, avatar, _)) => (name, avatar),
        Err(_) => (String::new(), String::new()),
    };
    if !client.has_device_id() {
        let _ = client.register_device().await;
    }

    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        if g.state.userid != auth.userid {
            g.state.vip_valid_until = 0;
        }
        g.state.token = auth.token;
        g.state.userid = auth.userid;
        g.state.nickname = nickname.clone();
        g.state.avatar = avatar;
        g.sync(&client);
    }

    claim_vip_after_login(state.inner(), &client).await;

    Ok(KugouLoginResult {
        need_account: false,
        accounts: Vec::new(),
        session: Some(KugouSession {
            logged_in: true,
            nickname,
            user_id: auth.userid,
            avatar_url: {
                let g = state.kugou.0.lock().map_err(err)?;
                cover_url(&g.state.avatar)
            },
            vip_until: {
                let g = state.kugou.0.lock().map_err(err)?;
                g.state.vip_valid_until
            },
            device_ready: true,
        }),
    })
}

#[tauri::command]
pub fn kugou_logout(state: State<'_, AppState>) -> CmdResult<()> {
    let mut g = state.kugou.0.lock().map_err(err)?;
    g.state.token.clear();
    g.state.userid = 0;
    g.state.nickname.clear();
    g.state.avatar.clear();
    g.state.vip_valid_until = 0;
    g.favorite_list = None;
    g.favorite_files.clear();
    g.favorite_hashes_cache.clear();
    g.favorite_hashes_at = 0;
    g.save();
    Ok(())
}

#[tauri::command]
pub async fn kugou_search(
    state: State<'_, AppState>,
    keyword: String,
    page: u32,
    limit: u32,
) -> CmdResult<Vec<OnlineSong>> {
    let keyword = keyword.trim().to_string();
    if keyword.is_empty() {
        return Ok(Vec::new());
    }
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let songs = client
        .search(&keyword, page.max(1), limit.clamp(1, 50))
        .await
        .map_err(err)?;

    let mut out = Vec::with_capacity(songs.len());
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        for s in songs {
            push_song(&mut g.catalog, &mut out, s);
        }
    }

    Ok(out)
}

/// 取播放地址。默认最高音质优先（flac → 320 → 128）。
///
/// 取之前先确保今天有畅听权益：酷狗的无损需要会员，过期会静默降成 128K。
#[tauri::command]
pub async fn kugou_song_url(
    state: State<'_, AppState>,
    hash: String,
    album_audio_id: String,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    cover_url: Option<String>,
    duration_ms: Option<i64>,
) -> CmdResult<Option<PlayInfo>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;

    let vip_until = snapshot.vip_valid_until;
    // 概念版青年 VIP 按次领取（每次约 3 小时），剩余不足 1 小时就提前续领：
    // 等到真正过期才领会出现权益窗口期，酷狗侧按非会员判定，取直链会失败
    if snapshot.is_logged_in() && vip_until <= now_secs() + 3600 {
        match claim_vip_auto(&state, &client, 8).await {
            Ok(hours) if hours > 0 => {
                add_vip_hours(&state, hours);
            }
            Ok(_) => {}
            Err(e) => audigo_core::debugln!("[kugou] 播放前自动领取畅听失败: {e}"),
        }
    }

    let settings = audigo_core::settings::load(&state.settings_path);
    let found = client
        .best_play_url_with(
            &hash,
            &album_audio_id,
            Quality::chain_for(&settings.preferred_quality),
        )
        .await
        .map_err(err)?;

    let mut found = found;
    // 只拿到试听片段说明权益判定为非会员（青年 VIP 时效按激活窗口算）：
    // 先领一次畅听时长再重试，权益生效后能拿到完整曲；拿不到就退回试听
    if let Some(p) = &found {
        if p.trial && snapshot.is_logged_in() {
            match claim_vip_auto(&state, &client, 8).await {
                Ok(hours) if hours > 0 => {
                    add_vip_hours(&state, hours);
                }
                Ok(_) => {}
                Err(e) => audigo_core::debugln!("[kugou] 试听转完整播放前领取畅听失败: {e}"),
            }
            if let Ok(Some(p2)) = client
                .best_play_url_with(
                    &hash,
                    &album_audio_id,
                    Quality::chain_for(&settings.preferred_quality),
                )
                .await
            {
                if !p2.trial {
                    found = Some(p2);
                }
            }
        }
    }

    // 播放即登记 catalog：队列/会话恢复出来的曲目未必在内存表里（重启后表是空的），
    // 不补登记的话 kugou_lyric 按 track_id 反查不到，界面就显示「暂无歌词」。
    if let Some(p) = &found {
        let id = online_id(&hash);
        if let Ok(mut g) = state.kugou.0.lock() {
            if g.catalog.get(&id).is_none() {
                g.catalog.insert(
                    id,
                    OnlineMeta {
                        hash: hash.clone(),
                        album_audio_id: album_audio_id.clone(),
                        duration_ms: duration_ms.unwrap_or(p.duration_sec as i64 * 1000),
                        title: title.unwrap_or_default(),
                        artist: artist.unwrap_or_default(),
                        album: album.unwrap_or_default(),
                        cover_url: cover_url.unwrap_or_default(),
                    },
                );
            }
        }
    }

    Ok(found.map(|p| PlayInfo {
        url: p.url,
        quality: p.quality.label().to_string(),
        ext: p.ext,
        bitrate: p.bitrate,
        size: p.size,
        duration_ms: p.duration_sec as i64 * 1000,
        trial: p.trial,
    }))
}

#[tauri::command]
pub async fn kugou_claim_vip(state: State<'_, AppState>) -> CmdResult<i64> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    if !snapshot.is_logged_in() {
        return Err("请先扫码登录".into());
    }
    let client = snapshot.client().map_err(err)?;
    let hours = claim_vip_quota(&client, 8).await?;
    if hours > 0 {
        add_vip_hours(&state, hours);
    }
    Ok(hours)
}

/// 启动时补领：只在实际过期或剩余不足 1 小时时触发，避免每次启动都打接口。
#[tauri::command]
pub async fn kugou_ensure_vip(state: State<'_, AppState>) -> CmdResult<i64> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    if !snapshot.is_logged_in() {
        return Ok(0);
    }
    if snapshot.vip_valid_until > now_secs() + 3600 {
        return Ok(0);
    }
    let client = snapshot.client().map_err(err)?;
    let hours = claim_vip_auto(&state, &client, 8).await?;
    if hours > 0 {
        add_vip_hours(&state, hours);
    }
    Ok(hours)
}

/// 逐字歌词，直接返回解析好的 `LyricDoc`。
///
/// 入参是曲目 id 而不是 hash：桌面歌词窗口独立，只有 trackId。
#[tauri::command]
pub async fn kugou_lyric(state: State<'_, AppState>, track_id: i64) -> CmdResult<Option<LyricDoc>> {
    let (snapshot, meta) = {
        let g = state.kugou.0.lock().map_err(err)?;
        (g.state.clone(), g.catalog.get(&track_id).cloned())
    };
    let Some(meta) = meta else {
        return Ok(None);
    };

    // 歌词本地缓存：以 hash 为 key，命中直接返回（离线也能看歌词）
    let cache_path = state
        .settings_path
        .parent()
        .map(|p| p.join("lyrics-cache").join(format!("{}.json", meta.hash.to_uppercase())));
    if let Some(path) = &cache_path {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(doc) = serde_json::from_str::<LyricDoc>(&raw) {
                if !doc.lines.is_empty() {
                    return Ok(Some(doc));
                }
            }
        }
    }

    let client = snapshot.client().map_err(err)?;
    let Some(raw) = client
        .lyric(
            &meta.hash,
            &meta.album_audio_id,
            meta.duration_ms.max(0) as u64,
        )
        .await
        .map_err(err)?
    else {
        return Ok(None);
    };

    let doc = audigo_core::lyrics::parse(&raw);
    if doc.lines.is_empty() {
        Ok(None)
    } else {
        // 写入歌词缓存（失败不影响返回）
        if let Some(path) = &cache_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string(&doc) {
                let _ = std::fs::write(path, json);
            }
        }
        Ok(Some(doc))
    }
}

/* ---------------- 发现页 / 榜单 ---------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankDto {
    rank_id: i64,
    name: String,
    cover_url: String,
    /// 更新频率文案，如「周五更新」
    update: String,
    intro: String,
    play_times: i64,
}

#[tauri::command]
pub async fn kugou_ranks(state: State<'_, AppState>) -> CmdResult<Vec<RankDto>> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let ranks = client.rank_list().await.map_err(err)?;
    Ok(ranks
        .into_iter()
        .map(|r| RankDto {
            rank_id: r.rank_id,
            name: r.name,
            cover_url: cover_url(&r.cover),
            update: r.update,
            intro: r.intro,
            play_times: r.play_times,
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankSongsDto {
    /// 榜单总曲目数
    total: u32,
    songs: Vec<OnlineSong>,
}

#[tauri::command]
pub async fn kugou_rank_songs(
    state: State<'_, AppState>,
    rank_id: i64,
    page: u32,
    limit: u32,
) -> CmdResult<RankSongsDto> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let page_data = client
        .rank_songs(rank_id, page.max(1), limit)
        .await
        .map_err(err)?;

    let mut out = Vec::with_capacity(page_data.songs.len());
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        for s in page_data.songs {
            push_song(&mut g.catalog, &mut out, s);
        }
    }
    Ok(RankSongsDto {
        total: page_data.total,
        songs: out,
    })
}

/* ---------------- 账号收藏（我喜欢） ---------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoritePage {
    total: u32,
    songs: Vec<OnlineSong>,
}

/// 拿「我喜欢」的 listid：先用 store 里的缓存，没有就问接口。
async fn favorite_list_id(
    state: &State<'_, AppState>,
    client: &source_kugou::Client,
) -> CmdResult<String> {
    let cached = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.favorite_list.clone().filter(|s| !s.is_empty())
    };
    if let Some(id) = cached {
        return Ok(id);
    }
    let id = client.favorite_list_id().await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    g.favorite_list = Some(id.clone());
    Ok(id)
}

#[tauri::command]
pub async fn kugou_favorites(
    state: State<'_, AppState>,
    page: u32,
    limit: u32,
) -> CmdResult<FavoritePage> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let list_id = favorite_list_id(&state, &client).await?;
    let data = client
        .list_songs(&list_id, page.max(1), limit.clamp(1, 100))
        .await
        .map_err(err)?;

    let mut out = Vec::with_capacity(data.songs.len());
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        for item in data.songs {
            g.favorite_files
                .insert(item.song.hash.clone(), item.file_id);
            push_song(&mut g.catalog, &mut out, item.song);
        }
    }
    Ok(FavoritePage {
        total: data.total,
        songs: out,
    })
}
/// 「我喜欢」hash 列表缓存有效期：5 分钟内切页面直接复用
const FAVORITE_HASHES_TTL_SECS: i64 = 5 * 60;

fn invalidate_favorite_hashes(state: &AppState) {
    if let Ok(mut g) = state.kugou.0.lock() {
        g.favorite_hashes_cache.clear();
        g.favorite_hashes_at = 0;
    }
}

#[tauri::command]
pub async fn kugou_favorite_hashes(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    let (snapshot, logged_in, cached) = {
        let g = state.kugou.0.lock().map_err(err)?;
        let fresh = now_secs() - g.favorite_hashes_at < FAVORITE_HASHES_TTL_SECS;
        (
            g.state.clone(),
            g.state.is_logged_in(),
            if fresh {
                Some(g.favorite_hashes_cache.clone())
            } else {
                None
            },
        )
    };
    if !logged_in {
        return Ok(Vec::new());
    }
    if let Some(hashes) = cached {
        return Ok(hashes);
    }
    let client = snapshot.client().map_err(err)?;
    let list_id = favorite_list_id(&state, &client).await?;

    const PAGE: u32 = 100;
    const MAX_PAGES: u32 = 10;
    let mut hashes = Vec::new();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut total;
    for page in 1..=MAX_PAGES {
        let chunk = client.list_songs(&list_id, page, PAGE).await.map_err(err)?;
        total = chunk.total;
        let empty = chunk.songs.is_empty();
        for item in chunk.songs {
            hashes.push(item.song.hash.clone());
            files.push((item.song.hash, item.file_id));
        }
        if empty || page * PAGE >= total {
            break;
        }
    }
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        for (hash, file_id) in files {
            g.favorite_files.insert(hash, file_id);
        }
        g.favorite_hashes_cache = hashes.clone();
        g.favorite_hashes_at = now_secs();
    }
    Ok(hashes)
}

/// 把一首在线曲目收藏进「我喜欢」。
#[tauri::command]
pub async fn kugou_favorite_add(state: State<'_, AppState>, track_id: i64) -> CmdResult<()> {
    let (snapshot, meta) = {
        let g = state.kugou.0.lock().map_err(err)?;
        (g.state.clone(), g.catalog.get(&track_id).cloned())
    };
    let meta = meta.ok_or_else(|| "找不到这首在线曲目，重新搜索一次".to_string())?;
    let client = snapshot.client().map_err(err)?;
    let list_id = favorite_list_id(&state, &client).await?;

    let song = meta_song(&meta);
    let file_id = client.add_song(&list_id, &song).await.map_err(err)?;
    let mut g = state.kugou.0.lock().map_err(err)?;
    g.favorite_files
        .insert(meta.hash, file_id.unwrap_or_default());
    drop(g);
    invalidate_favorite_hashes(&state);
    Ok(())
}

/// 取消收藏。接口只认 fileid：先查缓存，查不到就翻页找。
#[tauri::command]
pub async fn kugou_favorite_remove(state: State<'_, AppState>, track_id: i64) -> CmdResult<()> {
    let (snapshot, meta, cached) = {
        let g = state.kugou.0.lock().map_err(err)?;
        let meta = g.catalog.get(&track_id).cloned();
        let cached = meta
            .as_ref()
            .and_then(|m| g.favorite_files.get(&m.hash).cloned())
            .filter(|s| !s.is_empty());
        (g.state.clone(), meta, cached)
    };
    let meta = meta.ok_or_else(|| "找不到这首在线曲目，重新搜索一次".to_string())?;
    let client = snapshot.client().map_err(err)?;
    let list_id = favorite_list_id(&state, &client).await?;

    let mut file_id = cached;
    if file_id.is_none() {
        const PAGE: u32 = 100;
        let total = client.list_songs(&list_id, 1, 1).await.map_err(err)?.total;
        let pages = ((total.saturating_sub(1)) / PAGE + 1).min(30);
        'outer: for page in 1..=pages {
            let chunk = client.list_songs(&list_id, page, PAGE).await.map_err(err)?;
            for item in chunk.songs {
                if item.song.hash.eq_ignore_ascii_case(&meta.hash) {
                    file_id = Some(item.file_id);
                    break 'outer;
                }
            }
        }
    }
    let file_id = file_id.ok_or_else(|| "「我喜欢」里没找到这首歌".to_string())?;

    client.remove_song(&list_id, &file_id).await.map_err(err)?;
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        g.favorite_files.remove(&meta.hash);
    }
    invalidate_favorite_hashes(&state);
    Ok(())
}

/* ---------------- 云歌单（收藏目标选择） ---------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    list_id: String,
    name: String,
    cover: String,
    count: u32,
    is_default: bool,
}

fn playlist_of(l: source_kugou::UserList) -> Playlist {
    Playlist {
        list_id: l.list_id,
        name: l.name,
        cover: cover_url(&l.cover),
        count: l.count,
        is_default: l.is_default,
    }
}

/// 在云歌单里按 hash 找 fileid，删歌接口只认 fileid。
async fn find_playlist_file_id(
    client: &source_kugou::Client,
    list_id: &str,
    hash: &str,
) -> Result<String, String> {
    const PAGE: u32 = 100;
    let total = client.list_songs(list_id, 1, 1).await.map_err(err)?.total;
    let pages = ((total.saturating_sub(1)) / PAGE + 1).min(30);
    for page in 1..=pages {
        let chunk = client.list_songs(list_id, page, PAGE).await.map_err(err)?;
        for item in chunk.songs {
            if item.song.hash.eq_ignore_ascii_case(hash) {
                return Ok(item.file_id);
            }
        }
    }
    Err("这个歌单里没找到这首歌".into())
}

/// 把 OnlineMeta 还原成上游 add_song 需要的歌曲结构。
fn meta_song(meta: &OnlineMeta) -> source_kugou::SearchSong {
    source_kugou::SearchSong {
        title: meta.title.clone(),
        artist: meta.artist.clone(),
        artist_id: String::new(),
        album: meta.album.clone(),
        album_id: String::new(),
        hash: meta.hash.clone(),
        album_audio_id: meta.album_audio_id.clone(),
        duration_sec: meta.duration_ms.max(0) as u32 / 1000,
        pay_type: 0,
        privilege: 0,
        heat: 0,
        cover: meta.cover_url.clone(),
    }
}

/// 账号下的全部云歌单（含「我喜欢」）。
#[tauri::command]
pub async fn kugou_playlists(state: State<'_, AppState>) -> CmdResult<Vec<Playlist>> {
    let (snapshot, logged_in) = {
        let g = state.kugou.0.lock().map_err(err)?;
        (g.state.clone(), g.state.is_logged_in())
    };
    if !logged_in {
        return Ok(Vec::new());
    }
    let client = snapshot.client().map_err(err)?;
    let lists = client.user_lists().await.map_err(err)?;

    if let Some(fav) = lists
        .iter()
        .find(|l| l.name.contains("我喜欢"))
        .or_else(|| lists.iter().find(|l| l.is_default))
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        g.favorite_list = Some(fav.list_id.clone());
    }

    Ok(lists.into_iter().map(playlist_of).collect())
}

/// 任意云歌单里的歌，「我的收藏」页切换歌单时用。
#[tauri::command]
pub async fn kugou_playlist_songs(
    state: State<'_, AppState>,
    list_id: String,
    page: u32,
    limit: u32,
) -> CmdResult<FavoritePage> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let data = client
        .list_songs(&list_id, page.max(1), limit.clamp(1, 100))
        .await
        .map_err(err)?;

    // 只有「我喜欢」的 fileid 能拿来取消收藏，别的歌单不能污染缓存
    let fav_id = favorite_list_id(&state, &client).await?;
    let is_fav = fav_id == list_id;

    let mut out = Vec::with_capacity(data.songs.len());
    {
        let mut g = state.kugou.0.lock().map_err(err)?;
        for item in data.songs {
            if is_fav {
                g.favorite_files
                    .insert(item.song.hash.clone(), item.file_id);
            }
            push_song(&mut g.catalog, &mut out, item.song);
        }
    }
    Ok(FavoritePage {
        total: data.total,
        songs: out,
    })
}

/// 收藏到指定云歌单（「我喜欢」以外的歌单）。
#[tauri::command]
pub async fn kugou_playlist_add(
    state: State<'_, AppState>,
    track_id: i64,
    list_id: String,
) -> CmdResult<()> {
    let (snapshot, meta) = {
        let g = state.kugou.0.lock().map_err(err)?;
        (g.state.clone(), g.catalog.get(&track_id).cloned())
    };
    let meta = meta.ok_or_else(|| "找不到这首在线曲目，重新搜索一次".to_string())?;
    let client = snapshot.client().map_err(err)?;

    let song = meta_song(&meta);
    let file_id = client.add_song(&list_id, &song).await.map_err(err)?;

    let fav_id = favorite_list_id(&state, &client).await?;
    if fav_id == list_id {
        let mut g = state.kugou.0.lock().map_err(err)?;
        g.favorite_files
            .insert(meta.hash, file_id.unwrap_or_default());
        drop(g);
        invalidate_favorite_hashes(&state);
    }
    Ok(())
}

/// 新建云歌单。
#[tauri::command]
pub async fn kugou_playlist_create(
    state: State<'_, AppState>,
    name: String,
) -> CmdResult<Playlist> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("歌单名不能为空".into());
    }
    if name.chars().count() > 40 {
        return Err("歌单名最多 40 个字".into());
    }
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let list_id = client.create_list(&name).await.map_err(err)?;
    let lists = client.user_lists().await.map_err(err)?;
    lists
        .into_iter()
        .find(|l| l.list_id == list_id)
        .map(playlist_of)
        .ok_or_else(|| "歌单建好了，但账号列表里还没刷新出来".to_string())
}

/// 重命名云歌单。
#[tauri::command]
pub async fn kugou_playlist_rename(
    state: State<'_, AppState>,
    list_id: String,
    name: String,
) -> CmdResult<()> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("歌单名不能为空".into());
    }
    if name.chars().count() > 40 {
        return Err("歌单名最多 40 个字".into());
    }
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let lists = client.user_lists().await.map_err(err)?;
    if lists
        .iter()
        .any(|l| l.list_id == list_id && l.name.trim() == "默认收藏")
    {
        return Err("「默认收藏」是账号系统歌单，不能改名".into());
    }
    client.rename_list(&list_id, &name).await.map_err(err)
}

/// 删除云歌单；「我喜欢」不允许删。
#[tauri::command]
pub async fn kugou_playlist_delete(state: State<'_, AppState>, list_id: String) -> CmdResult<()> {
    let snapshot = {
        let g = state.kugou.0.lock().map_err(err)?;
        g.state.clone()
    };
    let client = snapshot.client().map_err(err)?;
    let fav_id = favorite_list_id(&state, &client).await?;
    if fav_id == list_id {
        return Err("「我喜欢」是账号默认收藏，不能删除".into());
    }
    let lists = client.user_lists().await.map_err(err)?;
    if lists
        .iter()
        .any(|l| l.list_id == list_id && l.name.trim() == "默认收藏")
    {
        return Err("「默认收藏」是账号系统歌单，不能删除".into());
    }
    client.delete_list(&list_id).await.map_err(err)
}

/// 从任意云歌单移除一首歌；自动按 hash 找 fileid。
#[tauri::command]
pub async fn kugou_playlist_remove(
    state: State<'_, AppState>,
    track_id: i64,
    list_id: String,
) -> CmdResult<()> {
    let (snapshot, meta) = {
        let g = state.kugou.0.lock().map_err(err)?;
        (g.state.clone(), g.catalog.get(&track_id).cloned())
    };
    let meta = meta.ok_or_else(|| "找不到这首在线曲目，重新搜索一次".to_string())?;
    let client = snapshot.client().map_err(err)?;
    let file_id = find_playlist_file_id(&client, &list_id, &meta.hash).await?;
    client.remove_song(&list_id, &file_id).await.map_err(err)?;

    let fav_id = favorite_list_id(&state, &client).await?;
    if fav_id == list_id {
        let mut g = state.kugou.0.lock().map_err(err)?;
        g.favorite_files.remove(&meta.hash);
        drop(g);
        invalidate_favorite_hashes(&state);
    }
    Ok(())
}
