use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::config::UA;
use crate::device::{default_params, get, now_secs, Auth, Device, Params};
use crate::error::{Error, Result};
use crate::sign::{android_signature, web_signature};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signing {
    Android,
    Web,
    /// 云歌单加密请求：靠 p/key 鉴权，不再额外加 signature
    None,
}

pub(crate) enum RequestBody<'a> {
    Text(&'a str),
    Bytes(&'a [u8]),
}

pub struct Client {
    pub http: reqwest::Client,
    pub device: Device,
    pub auth: Option<Auth>,
    /// 打开后会把关键接口的原始响应打到 stderr，便于排查签名/风控问题。
    pub debug: bool,
}

impl Client {
    pub fn new(device: Device) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .user_agent(UA)
            .build()?;
        Ok(Self {
            http,
            device,
            auth: None,
            debug: false,
        })
    }

    pub fn set_auth(&mut self, auth: Option<Auth>) {
        self.auth = auth;
    }

    pub fn defaults(&self) -> Params {
        default_params(&self.device, self.auth.as_ref())
    }

    pub fn userid(&self) -> u64 {
        self.auth.as_ref().map(|a| a.userid).unwrap_or(0)
    }

    pub fn token(&self) -> &str {
        self.auth.as_ref().map(|a| a.token.as_str()).unwrap_or("")
    }

    /// 发送请求。返回 (HTTP 状态, 原始字节, Set-Cookie 列表)。
    pub(crate) async fn execute(
        &self,
        base: &str,
        path: &str,
        mut params: Params,
        signing: Signing,
        body: Option<RequestBody<'_>>,
        router: Option<&str>,
        content_type: Option<&str>,
        tid: Option<&str>,
        extra_headers: &[(&str, &str)],
    ) -> Result<(u16, Vec<u8>, Vec<String>)> {
        let body_str = match &body {
            Some(RequestBody::Text(s)) => *s,
            _ => "",
        };
        let signature = match signing {
            Signing::Android => Some(android_signature(&params, body_str)),
            Signing::Web => Some(web_signature(&params, body_str)),
            Signing::None => None,
        };
        if let Some(signature) = signature {
            params.push(("signature".into(), signature));
        }
        if self.debug {
            crate::debugln!(
                "[http] {base}{path} params={:?} body={:?}",
                params,
                match &body {
                    Some(RequestBody::Text(s)) => s.to_string(),
                    Some(RequestBody::Bytes(b)) => format!("<{} bytes>", b.len()),
                    None => String::new(),
                }
            );
        }

        // 注意：url::form_urlencoded 的 Serializer 不是 Send，必须在 await 之前
        // 结束作用域，否则整个 async fn 的 Future 就不是 Send，Tauri 命令会编译失败。
        let url = {
            let mut query = url::form_urlencoded::Serializer::new(String::new());
            for (k, v) in &params {
                query.append_pair(k, v);
            }
            format!("{base}{path}?{}", query.finish())
        };

        let mut headers = HeaderMap::new();
        let dfid = get(&params, "dfid").unwrap_or("-").to_string();
        let mid = get(&params, "mid").unwrap_or("").to_string();
        if let Ok(v) = HeaderValue::from_str(&dfid) {
            headers.insert(HeaderName::from_static("dfid"), v);
        }
        if let Ok(v) = HeaderValue::from_str(&mid) {
            headers.insert(HeaderName::from_static("mid"), v);
        }
        if get(&params, "clienttime").is_none() {
            if let Ok(v) = HeaderValue::from_str(&now_secs().to_string()) {
                headers.insert(HeaderName::from_static("clienttime"), v);
            }
        } else if let Some(ct) = get(&params, "clienttime") {
            if let Ok(v) = HeaderValue::from_str(ct) {
                headers.insert(HeaderName::from_static("clienttime"), v);
            }
        }
        for (k, v) in [
            ("kg-rc", "1"),
            ("kg-thash", "5d816a0"),
            ("kg-rec", "1"),
            ("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F"),
        ] {
            headers.insert(HeaderName::from_static(k), HeaderValue::from_static(v));
        }
        if let Some(r) = router {
            if let Ok(v) = HeaderValue::from_str(r) {
                headers.insert(HeaderName::from_static("x-router"), v);
            }
        }
        if let Some(t) = tid {
            if let Ok(v) = HeaderValue::from_str(t) {
                headers.insert(HeaderName::from_static("kg-tid"), v);
            }
        }
        for (k, v) in extra_headers {
            if let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                headers.insert(name, value);
            }
        }

        let resp = if let Some(body) = body {
            let mut req = self.http.post(&url).headers(headers);
            req = match body {
                RequestBody::Text(text) => req.body(text.to_string()),
                RequestBody::Bytes(bytes) => req.body(bytes.to_vec()),
            };
            if let Some(ct) = content_type {
                req = req.header("content-type", ct);
            }
            req.send().await?
        } else {
            self.http.get(&url).headers(headers).send().await?
        };

        let status = resp.status().as_u16();
        let cookies: Vec<String> = resp
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .collect();
        let bytes = resp.bytes().await?.to_vec();
        Ok((status, bytes, cookies))
    }

    pub(crate) async fn call_json(
        &self,
        base: &str,
        path: &str,
        params: Params,
        signing: Signing,
        body: Option<&str>,
        router: Option<&str>,
    ) -> Result<serde_json::Value> {
        self.call_json_tid(base, path, params, signing, body, router, None)
            .await
    }

    /// 带 `kg-tid` 头的调用：开放平台（专辑、歌手）会校验这个头。
    pub(crate) async fn call_json_tid(
        &self,
        base: &str,
        path: &str,
        params: Params,
        signing: Signing,
        body: Option<&str>,
        router: Option<&str>,
        tid: Option<&str>,
    ) -> Result<serde_json::Value> {
        self.call_json_ext(base, path, params, signing, body, router, tid, &[])
            .await
    }

    /// 完全体：额外请求头。用于 `clearDefaultParams` 这类“query 为空但头必须有”的接口。
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn call_json_ext(
        &self,
        base: &str,
        path: &str,
        params: Params,
        signing: Signing,
        body: Option<&str>,
        router: Option<&str>,
        tid: Option<&str>,
        extra_headers: &[(&str, &str)],
    ) -> Result<serde_json::Value> {
        let content_type = body.map(|_| "application/json; charset=utf-8");
        let (_, bytes, _) = self
            .execute(
                base,
                path,
                params,
                signing,
                body.map(RequestBody::Text),
                router,
                content_type,
                tid,
                extra_headers,
            )
            .await?;
        parse_json(&bytes)
    }
}

pub fn parse_json(bytes: &[u8]) -> Result<serde_json::Value> {
    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(v) => Ok(v),
        Err(e) => {
            let text = String::from_utf8_lossy(bytes);
            let head: String = text.chars().take(200).collect();
            Err(Error::Json(format!("{e}；原始内容: {head}")))
        }
    }
}
