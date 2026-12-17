//! 固定输入校验手机号登录的三段加密，方便和 Node 参考实现逐字节对比。

use source_kugou::crypto::{aes256_hex, rsa_raw_hex_right_pad};
use source_kugou::sign::md5_hex;

fn main() {
    let temp_key = "abcdefghijklmnop";
    let md5 = md5_hex(temp_key);
    let key = md5.as_bytes();
    let iv = &md5.as_bytes()[md5.len() - 16..];

    let params = br#"{"mobile":"13800138000","code":"123456"}"#;
    println!("md5={md5}");
    println!("params={}", aes256_hex(params, key, iv).unwrap());

    let pk = format!("{{\"clienttime_ms\":1796548000000,\"key\":\"{temp_key}\"}}");
    println!("pk={}", rsa_raw_hex_right_pad(pk.as_bytes()).unwrap());

    let t1 = format!("|{}", 1796548000000u64);
    println!("t1={}", aes256_hex(t1.as_bytes(), key, iv).unwrap());

    let t2 = "guid-test|0f607264fc6318a92b9e13c65db7cd3c|mac-test|dev-test|1796548000000";
    println!("t2={}", aes256_hex(t2.as_bytes(), key, iv).unwrap());
}
