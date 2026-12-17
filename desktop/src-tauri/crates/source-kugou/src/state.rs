//! 本地持久化状态：设备身份 + 登录凭据 + 畅听 VIP 有效期。
//!
//! 全部落在本机文件里，不上传任何服务器。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::device::{Auth, Device};
use crate::error::Result;
use crate::http::Client;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub device: Device,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub userid: u64,
    #[serde(default)]
    pub nickname: String,
    /// 账号头像。登录时顺手拿到，账号页展示用。
    #[serde(default)]
    pub avatar: String,
    /// 畅听 VIP 到期时间（unix 秒）。到期前不必再领。
    #[serde(default)]
    pub vip_valid_until: i64,
}

impl State {
    pub fn new(device: Device) -> Self {
        Self {
            device,
            token: String::new(),
            userid: 0,
            nickname: String::new(),
            avatar: String::new(),
            vip_valid_until: 0,
        }
    }

    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(s) = serde_json::from_str::<State>(&text) {
                return s;
            }
        }
        let s = State::new(Device::load_or_create(&path.with_extension("device.json")));
        let _ = s.save(path);
        s
    }

    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let path: PathBuf = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        std::fs::write(path, text)
    }

    pub fn is_logged_in(&self) -> bool {
        !self.token.is_empty() && self.userid != 0
    }

    pub fn auth(&self) -> Option<Auth> {
        if self.is_logged_in() {
            Some(Auth {
                token: self.token.clone(),
                userid: self.userid,
                nickname: self.nickname.clone(),
            })
        } else {
            None
        }
    }

    pub fn client(&self) -> Result<Client> {
        let mut c = Client::new(self.device.clone())?;
        c.set_auth(self.auth());
        Ok(c)
    }

    pub fn vip_active(&self, now: i64) -> bool {
        self.vip_valid_until > now
    }
}
