use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::{APPID, CLIENTVER};

/// 统一的参数列表。保留插入顺序，签名时再排序。
pub type Params = Vec<(String, String)>;

pub fn set(params: &mut Params, key: &str, value: impl Into<String>) {
    let value = value.into();
    if let Some(slot) = params.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        params.push((key.to_string(), value));
    }
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Auth {
    pub token: String,
    pub userid: u64,
    #[serde(default)]
    pub nickname: String,
}

/// 设备身份。与账号无关，一旦生成就固定下来；换设备才会变。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub guid: String,
    pub dev: String,
    pub mac: String,
    pub webgl: String,
    pub mid: String,
    #[serde(default)]
    pub dfid: String,
}

/// UUID v4 判断（用于决定是否需要先对 GUID 取 MD5）。
pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, c) in b.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if *c != b'-' {
                    return false;
                }
            }
            _ => {
                if !c.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    b[14].eq_ignore_ascii_case(&b'4') && matches!(b[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
}

/// 对外使用的 GUID：UUID v4 先取 MD5，其余原样。
///
/// 上游 server 就是这么做的，`KUGOU_API_GUID` Cookie 里放的是这个值。
pub fn api_guid(raw: &str) -> String {
    if is_uuid_v4(raw) {
        crate::sign::md5_hex(raw)
    } else {
        raw.to_string()
    }
}

/// 由原始 GUID 派生 MID。
pub fn derive_mid(raw: &str) -> String {
    crate::sign::calculate_mid(&api_guid(raw))
}

impl Device {
    pub fn generate() -> Self {
        let guid = crate::crypto::random_uuid_v4();
        let mid = derive_mid(&guid);
        Self {
            guid,
            dev: crate::crypto::random_upper_alnum(10),
            mac: "02:00:00:00:00:00".into(),
            webgl: crate::crypto::random_digits(19),
            mid,
            dfid: String::new(),
        }
    }

    /// 用既定 GUID 构造（GUID 决定 MID，用于恢复既有身份）。
    pub fn from_guid(guid: &str) -> Self {
        Self {
            guid: guid.to_string(),
            dev: crate::crypto::random_upper_alnum(10),
            mac: "02:00:00:00:00:00".into(),
            webgl: crate::crypto::random_digits(19),
            mid: derive_mid(guid),
            dfid: String::new(),
        }
    }

    /// 上报/分发用的 GUID（UUID v4 会被 MD5）。
    pub fn api_guid(&self) -> String {
        api_guid(&self.guid)
    }

    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(d) = serde_json::from_str::<Device>(&text) {
                if !d.guid.is_empty() && !d.mid.is_empty() {
                    return d;
                }
            }
        }
        let d = Device::generate();
        let _ = d.save(path);
        d
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        std::fs::write(path, text)
    }

    pub fn cookie(&self, auth: Option<&Auth>) -> String {
        let mut parts = vec![
            format!(
                "dfid={}",
                if self.dfid.is_empty() {
                    "-"
                } else {
                    &self.dfid
                }
            ),
            format!("mid={}", self.mid),
            format!("KUGOU_API_GUID={}", self.api_guid()),
            format!("KUGOU_API_DEV={}", self.dev),
            format!("KUGOU_API_MAC={}", self.mac),
            format!("KUGOU_API_WEBGL={}", self.webgl),
            "KUGOU_API_PLATFORM=lite".to_string(),
        ];
        if let Some(a) = auth {
            if !a.token.is_empty() {
                parts.push(format!("token={}", a.token));
            }
            if a.userid != 0 {
                parts.push(format!("userid={}", a.userid));
            }
        }
        parts.join(";")
    }
}

/// 默认注入参数（对应上游 `defaultParams`）。
pub fn default_params(device: &Device, auth: Option<&Auth>) -> Params {
    let mut p: Params = Vec::new();
    p.push((
        "dfid".into(),
        if device.dfid.is_empty() {
            "-".into()
        } else {
            device.dfid.clone()
        },
    ));
    p.push(("mid".into(), device.mid.clone()));
    p.push(("uuid".into(), "-".into()));
    p.push(("appid".into(), APPID.to_string()));
    p.push(("clientver".into(), CLIENTVER.to_string()));
    p.push(("clienttime".into(), now_secs().to_string()));
    if let Some(a) = auth {
        if !a.token.is_empty() {
            p.push(("token".into(), a.token.clone()));
        }
        if a.userid != 0 {
            p.push(("userid".into(), a.userid.to_string()));
        }
    }
    p
}

pub fn merge(defaults: Params, overrides: Params) -> Params {
    let mut out = defaults;
    for (k, v) in overrides {
        set(&mut out, &k, v);
    }
    out
}

pub fn get<'a>(params: &'a Params, key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
