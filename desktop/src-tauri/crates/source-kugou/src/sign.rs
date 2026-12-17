//! 签名算法。全部是 MD5，逐字对齐上游客户端。

use md5::{Digest, Md5};

use crate::config::{APPID, SALT_ANDROID, SALT_SIGN_KEY, SALT_WEB};

pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn md5_hex(data: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(data.as_bytes());
    to_hex(&hasher.finalize())
}

/// MID = MD5(guid) 视为 128 位十六进制整数，转十进制字符串。
pub fn calculate_mid(guid: &str) -> String {
    let digest = md5_hex(guid);
    match u128::from_str_radix(&digest, 16) {
        Ok(v) => v.to_string(),
        Err(_) => String::new(),
    }
}

/// 参数按 `k=v` 拼成字符串后整体排序再连接（上游就是这么排的，不是按 key 排）。
fn joined_sorted(params: &[(String, String)]) -> String {
    let mut items: Vec<String> = params.iter().map(|(k, v)| format!("{k}={v}")).collect();
    items.sort();
    items.join("")
}

/// Android 签名：MD5(salt + 排序后的参数串 + body + salt)
pub fn android_signature(params: &[(String, String)], body: &str) -> String {
    md5_hex(&format!(
        "{SALT_ANDROID}{}{body}{SALT_ANDROID}",
        joined_sorted(params)
    ))
}

/// Web 签名：算法相同，盐不同。
pub fn web_signature(params: &[(String, String)], body: &str) -> String {
    md5_hex(&format!(
        "{SALT_WEB}{}{body}{SALT_WEB}",
        joined_sorted(params)
    ))
}

/// `key` 字段签名：MD5(hash + salt + appid + mid + userid)
pub fn sign_key(hash: &str, mid: &str, userid: u64, appid: u32) -> String {
    md5_hex(&format!("{hash}{SALT_SIGN_KEY}{appid}{mid}{userid}"))
}

/// 默认 appid 的 `key` 签名。
pub fn sign_key_default(hash: &str, mid: &str, userid: u64) -> String {
    sign_key(hash, mid, userid, APPID)
}

/// 推荐类接口 body 里的 `key`：MD5(appid + 概念版盐 + clientver + 时间戳)。
pub fn sign_params_key(clienttime: &str) -> String {
    md5_hex(&format!(
        "{APPID}{SALT_ANDROID}{}{clienttime}",
        crate::config::CLIENTVER
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_reference() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
    }

    /// 与真实服务端下发的 MID 交叉验证。
    ///
    /// 注意是**双重 MD5**：上游 server 在 GUID 为 UUID v4 时先取一次 MD5 作为
    /// `KUGOU_API_GUID`，再对该值做 `calculateMid`。
    #[test]
    fn mid_matches_server_issued_value() {
        let guid = "9f1c2b7e-4a3d-4c81-9b62-7d5e0a1c8f34";
        let api_guid = md5_hex(guid);
        assert_eq!(api_guid, "216810265d4c63b202c79844e877a63f");
        assert_eq!(
            calculate_mid(&api_guid),
            "126101341387151073758479340580242539283"
        );
    }

    #[test]
    fn signature_shape() {
        let params = vec![
            ("appid".to_string(), "3116".to_string()),
            ("dfid".to_string(), "abc".to_string()),
        ];
        let sig = android_signature(&params, "");
        assert_eq!(sig.len(), 32);
        // 排序后应为 appid=3116dfid=abc
        let expect = md5_hex(&format!(
            "{salt}appid=3116dfid=abc{salt}",
            salt = SALT_ANDROID
        ));
        assert_eq!(sig, expect);
    }
}
