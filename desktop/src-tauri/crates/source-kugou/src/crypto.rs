//! 加密工具：AES-128-CBC、RSA（PKCS#1 v1.5 / 裸模幂）、KRC 解密。

use std::io::Read;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use cipher::block_padding::Pkcs7;
use cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use rand::Rng;
use rsa::traits::PublicKeyParts;
use rsa::{BigUint, Pkcs1v15Encrypt, RsaPublicKey};

use crate::error::{Error, Result};
use crate::sign::md5_hex;

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

const KEY_ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const UPPER_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

pub fn random_from(alphabet: &[u8], n: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..n)
        .map(|_| alphabet[rng.gen_range(0..alphabet.len())] as char)
        .collect()
}

pub fn random_lower_alnum(n: usize) -> String {
    random_from(KEY_ALPHABET, n).to_lowercase()
}

pub fn random_upper_alnum(n: usize) -> String {
    random_from(UPPER_ALPHABET, n)
}

pub fn random_digits(n: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..n)
        .map(|_| char::from(b'0' + rng.gen_range(0u8..10)))
        .collect()
}

pub fn random_uuid_v4() -> String {
    let mut rng = rand::thread_rng();
    let mut b = [0u8; 16];
    rng.fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = crate::sign::to_hex(&b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// 由任意字符串派生出 16 字节 AES key 与 IV：取 MD5 十六进制串的前 16 / 后 16 个字符。
fn key_iv(secret: &str) -> ([u8; 16], [u8; 16]) {
    let md5 = md5_hex(secret);
    let bytes = md5.as_bytes();
    let mut key = [0u8; 16];
    let mut iv = [0u8; 16];
    key.copy_from_slice(&bytes[0..16]);
    iv.copy_from_slice(&bytes[16..32]);
    (key, iv)
}

/// 生成随机 6 位 key，AES-128-CBC/PKCS7 加密，返回 (key, base64 密文)。
pub fn playlist_aes_encrypt(plaintext_json: &str) -> (String, String) {
    let key = random_lower_alnum(6);
    let (k, iv) = key_iv(&key);
    let mut buf = vec![0u8; plaintext_json.len() + 16];
    buf[..plaintext_json.len()].copy_from_slice(plaintext_json.as_bytes());
    let ct = Aes128CbcEnc::new(&k.into(), &iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, plaintext_json.len())
        .expect("AES 加密缓冲区足够");
    (key, B64.encode(ct))
}

pub fn playlist_aes_decrypt(key: &str, ciphertext_b64: &str) -> Result<String> {
    let (k, iv) = key_iv(key);
    let mut data = B64
        .decode(ciphertext_b64)
        .map_err(|e| Error::Crypto(format!("base64 解码失败: {e}")))?;
    let pt = Aes128CbcDec::new(&k.into(), &iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut data)
        .map_err(|e| Error::Crypto(format!("AES 解密失败: {e}")))?;
    String::from_utf8(pt.to_vec()).map_err(|e| Error::Crypto(format!("UTF-8 解码失败: {e}")))
}

/// 手机号登录用的 AES-128-CBC/PKCS7，key/iv 直接由调用方给字节，输出 hex。
pub fn aes128_hex(data: &[u8], key: &[u8], iv: &[u8]) -> Result<String> {
    let mut k = [0u8; 16];
    let mut i = [0u8; 16];
    if key.len() != 16 || iv.len() != 16 {
        return Err(Error::Crypto("AES-128 key/iv 长度不是 16".into()));
    }
    k.copy_from_slice(key);
    i.copy_from_slice(iv);
    let mut buf = vec![0u8; data.len() + 16];
    buf[..data.len()].copy_from_slice(data);
    let ct = Aes128CbcEnc::new(&k.into(), &i.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, data.len())
        .map_err(|e| Error::Crypto(format!("AES 加密失败: {e}")))?;
    Ok(crate::sign::to_hex(ct))
}

/// 手机号登录里的 params / secu_params：key 是 MD5 十六进制串（32 个 ASCII 字符，
/// 也就是 32 字节），按 AES-256-CBC 处理；iv 取同一串的后 16 个字符。
pub fn aes256_decrypt_hex(hex: &str, key: &[u8], iv: &[u8]) -> Result<String> {
    let mut k = [0u8; 32];
    let mut i = [0u8; 16];
    if key.len() != 32 || iv.len() != 16 {
        return Err(Error::Crypto("AES-256 key/iv 长度不对".into()));
    }
    k.copy_from_slice(key);
    i.copy_from_slice(iv);
    let mut data = decode_hex(hex)?;
    let pt = Aes256CbcDec::new(&k.into(), &i.into())
        .decrypt_padded_mut::<Pkcs7>(&mut data)
        .map_err(|e| Error::Crypto(format!("AES 解密失败: {e}")))?;
    String::from_utf8(pt.to_vec()).map_err(|e| Error::Crypto(format!("UTF-8 解码失败: {e}")))
}

/// 手机号登录里的 t1/t2：AES-256-CBC/PKCS7，key/iv 是 32/16 个 ASCII 字符。
pub fn aes256_hex(data: &[u8], key: &[u8], iv: &[u8]) -> Result<String> {
    let mut k = [0u8; 32];
    let mut i = [0u8; 16];
    if key.len() != 32 || iv.len() != 16 {
        return Err(Error::Crypto("AES-256 key/iv 长度不对".into()));
    }
    k.copy_from_slice(key);
    i.copy_from_slice(iv);
    let mut buf = vec![0u8; data.len() + 16];
    buf[..data.len()].copy_from_slice(data);
    let ct = Aes256CbcEnc::new(&k.into(), &i.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, data.len())
        .map_err(|e| Error::Crypto(format!("AES 加密失败: {e}")))?;
    Ok(crate::sign::to_hex(ct))
}

/// 手机号登录返回的 `secu_params` 解密。
pub fn aes128_decrypt_hex(hex: &str, key: &[u8], iv: &[u8]) -> Result<String> {
    let mut k = [0u8; 16];
    let mut i = [0u8; 16];
    if key.len() != 16 || iv.len() != 16 {
        return Err(Error::Crypto("AES-128 key/iv 长度不是 16".into()));
    }
    k.copy_from_slice(key);
    i.copy_from_slice(iv);
    let mut data = decode_hex(hex)?;
    let pt = Aes128CbcDec::new(&k.into(), &i.into())
        .decrypt_padded_mut::<Pkcs7>(&mut data)
        .map_err(|e| Error::Crypto(format!("AES 解密失败: {e}")))?;
    String::from_utf8(pt.to_vec()).map_err(|e| Error::Crypto(format!("UTF-8 解码失败: {e}")))
}

fn decode_hex(s: &str) -> Result<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return Err(Error::Crypto("hex 长度不是偶数".into()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        let b = u8::from_str_radix(&s[i..i + 2], 16)
            .map_err(|e| Error::Crypto(format!("hex 解析失败: {e}")))?;
        out.push(b);
    }
    Ok(out)
}

fn public_key() -> Result<RsaPublicKey> {
    let n = BigUint::parse_bytes(crate::config::RSA_N_HEX.as_bytes(), 16)
        .ok_or_else(|| Error::Crypto("RSA 模数解析失败".into()))?;
    let e = BigUint::from(crate::config::RSA_E);
    RsaPublicKey::new(n, e).map_err(|e| Error::Crypto(format!("构造公钥失败: {e}")))
}

/// 标准 PKCS#1 v1.5 加密，输出小写 hex。
pub fn rsa_pkcs1_hex(data: &[u8]) -> Result<String> {
    let key = public_key()?;
    let mut rng = rand::thread_rng();
    let ct = key
        .encrypt(&mut rng, Pkcs1v15Encrypt, data)
        .map_err(|e| Error::Crypto(format!("RSA 加密失败: {e}")))?;
    Ok(crate::sign::to_hex(&ct))
}

/// 无填充裸 RSA，但明文**右补零**到模长后取模幂。
///
/// 手机号登录的 `pk` 走的是这个变体：参考实现里 `padded.set(buffer)`
/// 把明文放在缓冲区开头，而不是常见的左补零。两种填充算出的密文不同，
/// 服务端只认这一种。
pub fn rsa_raw_hex_right_pad(data: &[u8]) -> Result<String> {
    let key = public_key()?;
    let n = key.n();
    let e = key.e();
    let size = n.bits().div_ceil(8);
    if data.len() > size {
        return Err(Error::Crypto("明文超过 RSA 模长".into()));
    }
    let mut padded = vec![0u8; size];
    padded[..data.len()].copy_from_slice(data);
    let m = BigUint::from_bytes_be(&padded);
    let c = m.modpow(e, n);
    let bytes = c.to_bytes_be();
    let mut out = vec![0u8; size - bytes.len()];
    out.extend_from_slice(&bytes);
    Ok(crate::sign::to_hex(&out))
}

/// 无填充的裸 RSA（左补零到模长后取模幂）。
pub fn rsa_raw_hex(data: &[u8]) -> Result<String> {
    let key = public_key()?;
    let n = key.n();
    let e = key.e();
    let size = n.bits().div_ceil(8);
    if data.len() > size {
        return Err(Error::Crypto("明文超过 RSA 模长".into()));
    }
    let mut padded = vec![0u8; size];
    padded[size - data.len()..].copy_from_slice(data);
    let m = BigUint::from_bytes_be(&padded);
    let c = m.modpow(e, n);
    let bytes = c.to_bytes_be();
    let mut out = vec![0u8; size - bytes.len()];
    out.extend_from_slice(&bytes);
    Ok(crate::sign::to_hex(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_rsa_right_pad_matches_upstream() {
        let plain = r#"{"clienttime_ms":1796548000000,"key":"abcdefghijklmnop"}"#;
        let got = rsa_raw_hex_right_pad(plain.as_bytes())
            .unwrap()
            .to_uppercase();
        assert_eq!(
            got,
            "B473AA5E5BDD4A5DF14D2001656CD2311AD9590B8853339D135128753165942FE7BBE5EAF86619A8B61E6A76598FB821B9B3CCFEE5680C06EC670DEE653E86A0674720C45C249F9F608E2AE7739927A66DB8F0925CB51D3E335C95F3CBFB7A0C22B432923E5820BC8E551A3151B596A5DFC7429525CBF4F913BA751EF40AB67B"
        );
    }
}

/// KRC 解密：去 4 字节头 → 16 字节密钥循环异或 → zlib 解压。
pub fn decode_krc(content_b64: &str) -> Result<String> {
    const KEY: [u8; 16] = [
        64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105,
    ];
    let raw = B64
        .decode(content_b64)
        .map_err(|e| Error::Crypto(format!("KRC base64 解码失败: {e}")))?;
    if raw.len() <= 4 {
        return Err(Error::Crypto("KRC 内容过短".into()));
    }
    let body: Vec<u8> = raw[4..]
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ KEY[i % KEY.len()])
        .collect();
    let mut out = String::new();
    flate2::read::ZlibDecoder::new(&body[..])
        .read_to_string(&mut out)
        .map_err(|e| Error::Crypto(format!("KRC 解压失败: {e}")))?;
    Ok(out)
}
