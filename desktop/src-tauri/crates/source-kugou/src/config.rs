//! 酷狗概念版（lite）接口常量。
//!
//! 全部取自实测可用的客户端身份，改动任何一个都可能导致签名校验失败。

/// 概念版 appid
pub const APPID: u32 = 3116;
/// 概念版 clientver（默认注入值；部分接口会自己覆盖）
pub const CLIENTVER: u32 = 11440;
/// 来源 appid
pub const SRCAPPID: u32 = 2919;

/// Android 端请求签名盐（概念版）
pub const SALT_ANDROID: &str = "LnT6xpN3khm36zse0QzvmgTZ3waWdRSA";
/// Web 端请求签名盐（登录接口用）
pub const SALT_WEB: &str = "NVPh5oo715z5DIWAeQlhMDsWXXQV4hwt";
/// `key` 字段签名盐（概念版）
pub const SALT_SIGN_KEY: &str = "185672dd44712f60bb1736df5a377e82";

/// 概念版 RSA 公钥模数（1024 位，hex）。直接给 n/e，避免 PEM 解析差异。
pub const RSA_N_HEX: &str = "C40A2D0DA76511F3BB1CC2BBD3AFBD8BEA83B4D6B05B6C13EB8920C53F1AF7679B32BA0D0EDB843240EF1B836EFED3EE240734C14C1399FD6594D16AF22F52525D14D72E0155C6DCC8638D4F7BB94F3A0B1F4C29F991972F2A160A25EB0A9E724336BE7F69BBD319FFAB1C6DD8470B021DC434F3FABA89F4A2A01B33BDBDD08B";
pub const RSA_E: u64 = 65537;

/// 默认 UA（与上游客户端一致）
pub const UA: &str = "Android15-1070-11083-46-0-DiscoveryDRADProtocol-wifi";

pub const GATEWAY: &str = "https://gateway.kugou.com";
pub const LOGIN_BASE: &str = "https://login-user.kugou.com";
/// 手机号发码/验证码登录走旧登录域（官方 SDK 的 Service::Login）。
pub const LOGIN_SMS: &str = "http://login.user.kugou.com";
pub const LYRIC_BASE: &str = "https://lyrics.kugou.com";
pub const USER_BASE: &str = "https://userservice.kugou.com";
/// 开放平台（专辑、歌手详情）
pub const OPENAPI: &str = "https://openapi.kugou.com";
/// 扫码/手机号登录重试域
pub const LOGIN_RETRY: &str = "https://loginserviceretry.kugou.com";

/// 老的 v3 接口（榜单），不用签名，走 http。https 的证书链在部分环境握手失败。
pub const V3_BASE: &str = "http://mobilecdn.kugou.com";

/// `/song/url` 的概念版页面标识
pub const SONG_URL_PAGE_ID: &str = "967177915";
pub const SONG_URL_PPAGE_ID: &str = "356753938,823673182,967485191";
pub const SONG_URL_PID: &str = "411";
