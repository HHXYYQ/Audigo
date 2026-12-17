//! 手机号验证码登录。
//!
//! 扫码是主路径；这里补齐旧版有的短信登录。上游对概念版（lite）走 t1/t2
//! 双重 AES + 裸 RSA，参数一个都不能少，所以单独放一个文件。

use serde::Serialize;
use serde_json::{json, Value};

use crate::config::{LOGIN_RETRY, LOGIN_SMS};
use crate::crypto::{
    aes256_decrypt_hex, aes256_hex, random_from, random_lower_alnum, rsa_raw_hex_right_pad,
};
use crate::device::{now_secs, set, Auth};
use crate::error::{Error, Result};
use crate::http::{Client, Signing};
use crate::sign::{md5_hex, sign_params_key};

const T1_KEY: &str = "5e4ef500e9597fe004bd09a46d8add98";
const T1_IV: &str = "04bd09a46d8add98";
const T2_KEY: &str = "fd14b35e3f81af3817a20ae7adae7020";
const T2_IV: &str = "17a20ae7adae7020";

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 官方发码接口的 body 里只放脱敏手机号，完整号码在 AES `params` 里。
fn mask_mobile(mobile: &str) -> String {
    let digits = mobile.strip_prefix('+').unwrap_or(mobile);
    if digits.len() == 11 && digits.chars().all(|c| c.is_ascii_digit()) {
        format!("{}*****{}", &digits[..3], &digits[8..])
    } else if digits.len() > 4 {
        let head: String = digits.chars().take(2).collect();
        let tail = digits.chars().last().unwrap_or('0');
        format!("{head}*****{tail}")
    } else {
        digits.to_string()
    }
}

/// 一个手机号绑定多个酷狗账号时，供前端选择的目标账号。
#[derive(Debug, Clone, Serialize)]
pub struct CellphoneAccount {
    pub userid: u64,
    pub nickname: String,
    pub avatar: String,
    pub username: String,
}

/// 手机号登录的结果：要么直接拿到凭据，要么需要用户先选一个账号。
#[derive(Debug)]
pub enum CellphoneLogin {
    LoggedIn(Auth),
    NeedAccount(Vec<CellphoneAccount>),
}

fn as_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
}

fn as_text(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| value.get(*k).and_then(|v| v.as_str()))
        .unwrap_or_default()
        .to_string()
}

/// 34175 的响应结构在不同端上不完全一样，能抽多少抽多少。
fn accounts_from(value: &Value) -> Vec<CellphoneAccount> {
    let data = value.get("data").unwrap_or(&Value::Null);
    let list = data
        .get("info_list")
        .or_else(|| data.get("list"))
        .or_else(|| data.get("account_list"))
        .or_else(|| data.get("accounts"))
        .and_then(|v| v.as_array())
        .or_else(|| data.as_array());
    let Some(list) = list else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|item| {
            let userid = ["userid", "user_id", "UserId", "id"]
                .iter()
                .find_map(|k| item.get(*k).and_then(as_u64))?;
            Some(CellphoneAccount {
                userid,
                nickname: as_text(item, &["nickname", "nick_name", "name", "username"]),
                avatar: as_text(item, &["pic", "avatar", "headimg", "head_img", "img"]),
                username: as_text(item, &["username", "user_name", "account"]),
            })
        })
        .collect()
}

impl Client {
    /// 发送短信验证码。返回 true 表示上游受理。
    ///
    /// 旧版 `/v7/send_mobile_code` 是明文 body，实测可能 `status=1` 但不下发；
    /// 当前官方走 `/v8/send_mobile_code`：body 里手机号脱敏，完整号码放 AES
    /// `params`，并用 `pk` 包临时 key。
    pub async fn send_captcha(&self, mobile: &str) -> Result<bool> {
        let mobile = mobile.trim();
        if mobile.len() != 11 || !mobile.chars().all(|c| c.is_ascii_digit()) {
            return Err(Error::Api {
                code: 20010,
                msg: "手机号格式不正确".into(),
            });
        }

        let clienttime_ms = now_millis();
        // 官方 AesSessionKey：16 字节随机数 → 32 个十六进制字符。
        let temp_key = random_from(b"0123456789abcdef", 32);
        let digest = md5_hex(&temp_key);
        let params_plain = serde_json::to_vec(&json!({ "mobile": mobile }))
            .map_err(|e| Error::Crypto(format!("params 序列化失败: {e}")))?;
        let params = aes256_hex(&params_plain, digest.as_bytes(), &digest.as_bytes()[16..32])?;
        let pk_plain = format!(r#"{{"clienttime_ms":{clienttime_ms},"key":"{temp_key}"}}"#);
        let pk = rsa_raw_hex_right_pad(pk_plain.as_bytes())?.to_uppercase();
        let body = json!({
            "businessid": 5,
            "clienttime_ms": clienttime_ms,
            "mobile": mask_mobile(mobile),
            "params": params,
            "pk": pk,
            // v8 官方匿名发码路径是字符串 "1"，不是旧版的数字 3。
            "plat": "1",
        })
        .to_string();

        let mut query = self.defaults();
        // 官方客户端即使匿名也会带空 token / userid=0；保持与签名原文一致。
        if !query.iter().any(|(k, _)| k == "token") {
            set(&mut query, "token", "");
        }
        if !query.iter().any(|(k, _)| k == "userid") {
            set(&mut query, "userid", "0");
        }
        // v8 是概念版 5.2.2 起的发码协议，带上对应 clientver 更稳。
        set(&mut query, "clientver", "11520");

        let v = self
            .call_json(
                LOGIN_SMS,
                "/v8/send_mobile_code",
                query,
                Signing::Android,
                Some(&body),
                None,
            )
            .await?;

        let status = v.get("status").and_then(|x| x.as_i64());
        let code = v.get("error_code").and_then(|x| x.as_i64()).unwrap_or(0);
        if status == Some(1) && code == 0 {
            return Ok(true);
        }
        let msg = v
            .get("error")
            .or_else(|| v.get("error_msg"))
            .or_else(|| v.get("errmsg"))
            .and_then(|x| x.as_str())
            .unwrap_or("验证码发送失败");
        Err(Error::Api {
            code: if code != 0 {
                code
            } else {
                status.unwrap_or(-1)
            },
            msg: msg.to_string(),
        })
    }

    /// 手机号 + 验证码登录。成功后把 token 写进 client。
    pub async fn login_cellphone(
        &mut self,
        mobile: &str,
        code: &str,
        userid: Option<u64>,
    ) -> Result<CellphoneLogin> {
        let date_time = now_secs() * 1000;
        let temp_key = random_lower_alnum(16);
        let md5 = md5_hex(&temp_key);
        let aes_key = md5.as_bytes()[..32].to_vec();
        let aes_iv = md5.as_bytes()[md5.len() - 16..].to_vec();

        let plain = json!({ "mobile": mobile, "code": code }).to_string();
        let enc_params = aes256_hex(plain.as_bytes(), &aes_key, &aes_iv)?;

        let pk_plain = json!({ "clienttime_ms": date_time, "key": temp_key }).to_string();
        let pk = rsa_raw_hex_right_pad(pk_plain.as_bytes())?.to_uppercase();

        let t2_plain = format!(
            "{}|0f607264fc6318a92b9e13c65db7cd3c|{}|{}|{}",
            self.device.api_guid(),
            self.device.mac,
            self.device.dev,
            date_time
        );
        let t2 = aes256_hex(t2_plain.as_bytes(), T2_KEY.as_bytes(), T2_IV.as_bytes())?;
        let t1 = aes256_hex(
            format!("|{date_time}").as_bytes(),
            T1_KEY.as_bytes(),
            T1_IV.as_bytes(),
        )?;

        let masked = format!(
            "{}*****{}",
            mobile.chars().take(2).collect::<String>(),
            mobile
                .chars()
                .nth(10)
                .map(|c| c.to_string())
                .unwrap_or_default()
        );

        let body = format!(
            concat!(
                "{{\"plat\":1,\"support_multi\":1,\"t1\":\"{t1}\",\"t2\":\"{t2}\",",
                "\"clienttime_ms\":{date_time},\"mobile\":\"{masked}\",",
                "\"key\":\"{key}\",\"pk\":\"{pk}\",\"params\":\"{params}\",",
                "{userid}\"dfid\":\"{dfid}\",\"dev\":\"{dev}\",\"gitversion\":\"5f0b7c4\"}}"
            ),
            t1 = t1,
            t2 = t2,
            date_time = date_time,
            masked = masked,
            key = sign_params_key(&date_time.to_string()),
            pk = pk,
            params = enc_params,
            userid = userid
                .map(|id| format!("\"userid\":{id},"))
                .unwrap_or_default(),
            dfid = if self.device.dfid.is_empty() {
                "-"
            } else {
                self.device.dfid.as_str()
            },
            dev = self.device.dev,
        );

        let v = self
            .call_json_ext(
                LOGIN_RETRY,
                "/v7/login_by_verifycode",
                {
                    // 登录接口必须匿名：带当前账号的 token/userid 会覆盖掉
                    // 手机号对应的账号列表，直接返回 20006。
                    let mut params = self.defaults();
                    params.retain(|(k, _)| k != "token" && k != "userid");
                    params
                },
                Signing::Android,
                Some(&body),
                None,
                None,
                &[
                    ("support-calm", "1"),
                    ("User-Agent", "Android16-1070-11440-130-0-LOGIN-wifi"),
                ],
            )
            .await?;

        if v.get("status").and_then(|x| x.as_i64()) != Some(1) {
            let code = v.get("error_code").and_then(|x| x.as_i64()).unwrap_or(-1);
            if code == 34175 {
                return Ok(CellphoneLogin::NeedAccount(accounts_from(&v)));
            }
            let msg = match code {
                20020 => "验证码已过期，请重新发送",
                20021 | 34182 => "验证码错误或已失效",
                20006 => "登录签名校验失败",
                20010 | 20002 => "登录参数不正确",
                _ => v
                    .get("error")
                    .or_else(|| v.get("errmsg"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("登录失败"),
            };
            return Err(Error::Api {
                code,
                msg: msg.to_string(),
            });
        }

        let mut data = v.get("data").cloned().unwrap_or(Value::Null);
        if let Some(secu) = data.get("secu_params").and_then(|x| x.as_str()) {
            if !secu.is_empty() {
                if let Ok(text) = aes256_decrypt_hex(secu, &aes_key, &aes_iv) {
                    if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                        if let (Some(obj), Some(extra)) = (data.as_object_mut(), parsed.as_object())
                        {
                            for (k, val) in extra {
                                obj.insert(k.clone(), val.clone());
                            }
                        }
                    }
                }
            }
        }

        let token = data
            .get("token")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if token.is_empty() {
            return Err(Error::Api {
                code: -1,
                msg: "登录成功但没有拿到 token".into(),
            });
        }
        let userid = data
            .get("userid")
            .and_then(|x| x.as_u64())
            .or_else(|| {
                data.get("userid")
                    .and_then(|x| x.as_str())
                    .and_then(|s| s.parse().ok())
            })
            .unwrap_or(0);
        let auth = Auth {
            token,
            userid,
            nickname: String::new(),
        };
        self.auth = Some(auth.clone());
        Ok(CellphoneLogin::LoggedIn(auth))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_mobile_like_official_body() {
        assert_eq!(mask_mobile("13812345678"), "138*****678");
        assert_eq!(mask_mobile("+13812345678"), "138*****678");
    }

    #[test]
    fn parses_multi_account_list() {
        let value = json!({
            "status": 0,
            "error_code": 34175,
            "data": {
                "info_list": [
                    { "userid": 677084260, "nickname": "HJH", "pic": "http://a/1.jpg", "username": "hjh" },
                    { "user_id": "123456789", "name": "另一个账号" }
                ]
            }
        });
        let accounts = accounts_from(&value);
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].userid, 677084260);
        assert_eq!(accounts[0].nickname, "HJH");
        assert_eq!(accounts[1].userid, 123456789);
    }
}
