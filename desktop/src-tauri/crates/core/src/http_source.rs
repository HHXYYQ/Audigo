//! 在线音频流：把 HTTP(S) 地址包装成 symphonia 能用的 `MediaSource`。
//!
//! 关键点：酷狗 CDN 支持 `Range`，所以跳转不需要先下载整首歌——每次 seek 只是
//! 丢弃当前连接、带新的 `bytes=` 重新连一次。flac 一集 30MB，先下完再播是不能接受的。
//!
//! 这个类型必须 `Send + Sync`（symphonia 的要求），而 `reqwest::blocking::Response`
//! 本身不保证 `Sync`，所以连接状态放进 `Mutex`。

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use symphonia::core::io::MediaSource;

use crate::{CoreError, Result};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AudiGo/2.0";

pub struct HttpMediaSource {
    client: reqwest::blocking::Client,
    url: String,
    inner: Mutex<Inner>,
}

struct CacheSink {
    file: File,
    part_path: PathBuf,
    final_path: PathBuf,
}

impl CacheSink {
    fn finish(mut self) {
        let _ = self.file.flush();
        drop(self.file);
        let _ = std::fs::rename(&self.part_path, &self.final_path);
    }
}

struct Inner {
    resp: Option<reqwest::blocking::Response>,
    pos: u64,
    total: Option<u64>,
    /// 边播边写的缓存；用户 seek 时直接放弃，避免留下带洞的文件。
    cache: Option<CacheSink>,
}

impl HttpMediaSource {
    pub fn new(url: &str) -> Result<Self> {
        Self::new_with_cache(url, None)
    }

    /// `cache` 是 (临时文件, 完成后的文件)。临时文件只允许从头顺序写。
    pub fn new_with_cache(url: &str, cache: Option<(PathBuf, PathBuf)>) -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // 不设总超时：一首无损要连续读几十秒
            .user_agent(UA)
            .build()
            .map_err(|e| CoreError::Audio(format!("创建 HTTP 客户端失败: {e}")))?;

        let cache = if let Some((part_path, final_path)) = cache {
            if let Some(parent) = part_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let _ = std::fs::remove_file(&part_path);
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .read(true)
                .truncate(true)
                .open(&part_path)?;
            Some(CacheSink {
                file,
                part_path,
                final_path,
            })
        } else {
            None
        };

        Ok(Self {
            client,
            url: url.to_string(),
            inner: Mutex::new(Inner {
                resp: None,
                pos: 0,
                total: None,
                cache,
            }),
        })
    }

    /// 确保 `inner.resp` 从 `inner.pos` 开始可用。
    fn connect(&self, inner: &mut Inner) -> Result<()> {
        if inner.resp.is_some() {
            return Ok(());
        }
        let start = inner.pos;
        let mut resp = self
            .client
            .get(&self.url)
            .header(reqwest::header::RANGE, format!("bytes={start}-"))
            .send()
            .map_err(|e| CoreError::Audio(format!("在线音频连接失败: {e}")))?;

        let mut status = resp.status();
        // 跳转位置超出音频实际长度时服务器会回 416；从头取再跳到目标，
        // 避免直接把错误抛给解码器导致整首歌停播。
        let mut from_zero = false;
        if status.as_u16() == 416 && start > 0 {
            resp = self
                .client
                .get(&self.url)
                .header(reqwest::header::RANGE, "bytes=0-")
                .send()
                .map_err(|e| CoreError::Audio(format!("在线音频连接失败: {e}")))?;
            status = resp.status();
            from_zero = true;
        }
        if !status.is_success() {
            return Err(CoreError::Audio(format!(
                "在线音频返回 {}",
                status.as_u16()
            )));
        }

        // 206 时从 Content-Range 拿总长；200/416 回退说明从 0 开始，
        // 需要自己丢掉前面 start 个字节，保持 inner.pos 与实际读取位置一致。
        if let Some(total) = parse_total(resp.headers()) {
            inner.total = Some(total);
        }

        if status.as_u16() == 200 || from_zero {
            if status.as_u16() == 200 {
                inner.total = resp.content_length().or(inner.total);
            }
            if start > 0 {
                let mut skipped = 0u64;
                let mut scratch = [0u8; 16 * 1024];
                while skipped < start {
                    let want = (start - skipped).min(scratch.len() as u64) as usize;
                    let n = resp
                        .read(&mut scratch[..want])
                        .map_err(|e| CoreError::Audio(format!("跳过已读字节失败: {e}")))?;
                    if n == 0 {
                        break;
                    }
                    skipped += n as u64;
                }
                inner.resp = Some(resp);
                return Ok(());
            }
        }

        inner.resp = Some(resp);
        Ok(())
    }

    /// 连接已断但还没读到末尾时，重新连一次（网络抖动）。
    fn reconnect(&self, inner: &mut Inner) -> Result<()> {
        inner.resp = None;
        self.connect(inner)
    }
}

/// 把跳转位置钳到音频最后一个字节以内，避免 Range 请求 416
fn clamp_seek_target(target: u64, total: Option<u64>) -> u64 {
    match total {
        Some(total) if total > 0 => target.min(total - 1),
        _ => target,
    }
}

fn parse_total(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    if let Some(range) = headers
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
    {
        // bytes 0-1/12345
        if let Some(total) = range.rsplit('/').next() {
            if let Ok(n) = total.trim().parse::<u64>() {
                return Some(n);
            }
        }
    }
    headers
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
}

impl Read for HttpMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // 网络抖动导致的连接中断在这里重连后继续读。
        // 绝对不能返回 Ok(0)——对上层来说 Ok(0) 是流结束信号，
        // 会把"播到一半断线"伪装成"歌播完了"，提前切歌。
        let mut retries: u32 = 0;
        loop {
            let Ok(mut inner) = self.inner.lock() else {
                return Err(std::io::Error::other("音频流锁已中毒"));
            };

            if inner.resp.is_none() {
                self.connect(&mut inner)
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
            }

            let mut resp = inner.resp.take().expect("刚连接过");
            let result = resp.read(buf);

            match result {
                Ok(0) => {
                    // 到底是播完了还是连接断了
                    let done = inner.total.map(|t| inner.pos >= t).unwrap_or(true);
                    if done {
                        drop(resp);
                        if let Some(cache) = inner.cache.take() {
                            cache.finish();
                        }
                        return Ok(0);
                    }
                    drop(resp);
                    inner.resp = None;
                    retries += 1;
                    if retries > 3 {
                        return Err(std::io::Error::other("在线音频连接中断"));
                    }
                    self.reconnect(&mut inner)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                    // 重连成功，继续循环读数据
                }
                Ok(n) => {
                    let write_at = inner.pos;
                    if let Some(cache) = inner.cache.as_mut() {
                        // symphonia 会预读，写入必须按原始文件偏移，不能顺序追加。
                        if cache.file.seek(SeekFrom::Start(write_at)).is_ok()
                            && cache.file.write_all(&buf[..n]).is_ok()
                        {
                            // 写缓存失败不影响播放，下一次 seek/结束时放弃即可。
                        } else {
                            inner.cache = None;
                        }
                    }
                    inner.pos += n as u64;
                    // 有些解码器读到音频数据末尾就停了，不会再多读一次触发 EOF；
                    // 只要字节数已经覆盖 Content-Length，就把缓存收尾。
                    if inner.total.map(|t| inner.pos >= t).unwrap_or(false) {
                        if let Some(cache) = inner.cache.take() {
                            cache.finish();
                        }
                    }
                    inner.resp = Some(resp);
                    return Ok(n);
                }
                Err(e) => {
                    // 连接被对端掐断（如 IncompleteBody）也按网络抖动处理：
                    // 丢掉旧连接后重连续读，不能直接把错误抛给解码器——
                    // 解码器会把非 EOF 错误当成流结束，整首歌提前中止。
                    drop(resp);
                    inner.resp = None;
                    retries += 1;
                    if retries > 3 {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(120 * retries as u64));
                    self.reconnect(&mut inner)
                        .map_err(|re| std::io::Error::other(re.to_string()))?;
                }
            }
        }
    }
}

impl Seek for HttpMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let Ok(mut inner) = self.inner.lock() else {
            return Err(std::io::Error::other("音频流锁已中毒"));
        };

        let target: i128 = match pos {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::Current(delta) => inner.pos as i128 + delta as i128,
            SeekFrom::End(delta) => {
                if inner.total.is_none() {
                    // 先探一次总长：读 1 个字节就能拿到 Content-Range
                    inner.resp = None;
                    inner.pos = 0;
                    self.connect(&mut inner)
                        .map_err(|e| std::io::Error::other(e.to_string()))?;
                }
                let total = inner.total.unwrap_or(0) as i128;
                total + delta as i128
            }
        };

        if target < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "跳转到负数位置",
            ));
        }
        // 元数据时长与实际文件长度可能有偏差，钳到最后一字节以内，避免 Range 416
        let target = clamp_seek_target(target as u64, inner.total);

        inner.pos = target;
        // 丢掉旧连接，下次 read 会带新的 Range 重连。
        // 缓存只支持从头顺序写完；一旦跳转，当前这份缓存就作废。
        if inner.cache.is_some() {
            if let Some(cache) = inner.cache.take() {
                let _ = std::fs::remove_file(&cache.part_path);
            }
        }
        inner.resp = None;
        Ok(inner.pos)
    }
}

impl MediaSource for HttpMediaSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.inner.lock().ok().and_then(|i| i.total)
    }
}

#[cfg(test)]
mod tests {
    use super::clamp_seek_target;

    #[test]
    fn seek_clamps_to_last_byte() {
        assert_eq!(clamp_seek_target(100, Some(1000)), 100);
        assert_eq!(clamp_seek_target(1000, Some(1000)), 999);
        assert_eq!(clamp_seek_target(5000, Some(1000)), 999);
    }

    #[test]
    fn seek_without_known_length_is_untouched() {
        assert_eq!(clamp_seek_target(5000, None), 5000);
        assert_eq!(clamp_seek_target(5000, Some(0)), 5000);
    }
}
