use crate::config;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("网络请求失败: {0}")]
    Http(#[from] reqwest::Error),
    #[error("接口错误 {code}: {msg}")]
    Api { code: i64, msg: String },
    #[error("数据解析失败: {0}")]
    Json(String),
    #[error("加解密失败: {0}")]
    Crypto(String),
    #[error("文件读写失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 从响应里判断是否失败：`status==0` 或 `error_code` 非 0。
pub fn check(value: &serde_json::Value) -> Result<()> {
    let status = value.get("status").and_then(|v| v.as_i64()).unwrap_or(1);
    let code = value
        .get("error_code")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if status == 0 || code != 0 {
        let msg = value
            .get("error")
            .or_else(|| value.get("error_msg"))
            .or_else(|| value.get("errmsg"))
            .and_then(|v| v.as_str())
            .unwrap_or("未知错误");
        return Err(Error::Api {
            code: if code != 0 { code } else { status },
            msg: msg.to_string(),
        });
    }
    Ok(())
}

pub fn api_err(code: i64, msg: impl Into<String>) -> Error {
    Error::Api {
        code,
        msg: msg.into(),
    }
}

/// 便于在示例与上层打印身份信息。
pub fn describe() -> String {
    format!("kugou lite appid={}", config::APPID)
}
