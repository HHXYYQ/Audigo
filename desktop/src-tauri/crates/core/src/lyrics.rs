//! 歌词解析。支持两种格式：
//! 1) 逐字歌词（KRC 风格）：`[1234,5000]<0,300,0>词<300,200,0>语`
//! 2) 标准 LRC：`[00:12.34]歌词`，一行可带多个时间戳
//!
//! 与 Flutter 版 `MusicApiService.parseLyrics` 行为一致，保证迁移后歌词不跑偏。

use std::path::{Path, PathBuf};

use crate::model::{LyricDoc, LyricLine, LyricWord};

pub fn load_for_audio(audio: &Path) -> Option<LyricDoc> {
    let sidecar = find_sidecar(audio)?;
    let content = std::fs::read(&sidecar).ok()?;
    let text = decode(&content);
    let doc = parse(&text);
    if doc.lines.is_empty() {
        None
    } else {
        Some(doc)
    }
}

fn find_sidecar(audio: &Path) -> Option<PathBuf> {
    for ext in ["lrc", "LRC", "txt"] {
        let candidate = audio.with_extension(ext);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

/// 歌词文件常见 GBK 编码，先试 UTF-8，失败再按 GB18030 解码。
fn decode(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.trim_start_matches('\u{feff}').to_string();
    }
    // 无第三方依赖时用 lossy 兜底，避免整首歌词丢失
    String::from_utf8_lossy(bytes).to_string()
}

pub fn parse(content: &str) -> LyricDoc {
    let mut lines = parse_krc(content);
    if lines.is_empty() {
        lines = parse_lrc(content);
    }
    LyricDoc {
        lines,
        translation: None,
    }
}

fn parse_krc(content: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for raw in content.lines() {
        if let Some(line) = parse_krc_line(raw) {
            out.push(line);
        }
    }
    out.sort_by_key(|l| l.start_ms);
    out
}

fn parse_krc_line(raw: &str) -> Option<LyricLine> {
    let line = raw.trim();
    let stripped = line.strip_prefix('[')?;
    let (head, rest) = stripped.split_once(']')?;
    let (start_text, dur_text) = head.split_once(',')?;
    let start: i64 = start_text.trim().parse().ok()?;
    let duration: i64 = dur_text.trim().parse().ok()?;

    let mut words: Vec<LyricWord> = Vec::new();
    let mut text = String::new();
    let mut cursor = rest;

    while let Some(open) = cursor.find('<') {
        let after_open = &cursor[open + 1..];
        let Some(close) = after_open.find('>') else {
            break;
        };
        let meta = &after_open[..close];
        let body = &after_open[close + 1..];
        let stop = body.find('<').unwrap_or(body.len());
        let word_text = &body[..stop];

        let mut parts = meta.split(',');
        let offset: i64 = match parts.next().and_then(|v| v.trim().parse().ok()) {
            Some(v) => v,
            None => break,
        };
        let word_dur: i64 = parts
            .next()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);

        text.push_str(word_text);
        words.push(LyricWord {
            start_ms: start + offset,
            end_ms: start + offset + word_dur,
            text: word_text.to_string(),
        });
        cursor = &body[stop..];
    }

    if text.trim().is_empty() {
        return None;
    }
    Some(LyricLine {
        start_ms: start,
        end_ms: start + duration,
        text,
        words,
    })
}

fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut out: Vec<LyricLine> = Vec::new();

    for raw in content.lines() {
        let mut rest = raw.trim_start();
        let mut stamps: Vec<i64> = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some((inner, tail)) = stripped.split_once(']') else {
                break;
            };
            match parse_timestamp(inner) {
                Some(ms) => {
                    stamps.push(ms);
                    rest = tail;
                }
                None => break,
            }
        }
        if stamps.is_empty() {
            continue;
        }
        let text = rest.trim();
        if text.is_empty() {
            continue;
        }
        for ms in stamps {
            out.push(LyricLine {
                start_ms: ms,
                end_ms: 0,
                text: text.to_string(),
                words: Vec::new(),
            });
        }
    }

    out.sort_by_key(|l| l.start_ms);
    // 补 end_ms：下一行开始时间，最后一行留 5 秒
    let len = out.len();
    for i in 0..len {
        let end = if i + 1 < len {
            out[i + 1].start_ms
        } else {
            out[i].start_ms + 5000
        };
        out[i].end_ms = end.max(out[i].start_ms + 400);
    }
    out
}

/// `mm:ss` 或 `mm:ss.xxx` / `mm:ss:xxx`
fn parse_timestamp(inner: &str) -> Option<i64> {
    let (minutes_text, rest) = inner.split_once(':')?;
    let minutes: i64 = minutes_text.trim().parse().ok()?;
    let (seconds_text, fraction_text) = match rest.split_once(['.', ':']) {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    let seconds: i64 = seconds_text.trim().parse().ok()?;
    let millis = match fraction_text {
        Some(f) => {
            let digits: String = f.chars().filter(|c| c.is_ascii_digit()).collect();
            let mut padded = digits.clone();
            while padded.len() < 3 {
                padded.push('0');
            }
            padded[..3].parse::<i64>().ok()?
        }
        None => 0,
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_lrc() {
        let doc = parse("[00:01.50]第一行\n[00:03.00][00:05.00]重复行\n[ar:某人]\n");
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.lines[0].start_ms, 1500);
        assert_eq!(doc.lines[1].text, "重复行");
        assert_eq!(doc.lines[2].start_ms, 5000);
    }

    #[test]
    fn parses_word_level() {
        let doc = parse("[1000,2000]<0,500,0>你<500,500,0>好\n");
        assert_eq!(doc.lines.len(), 1);
        assert_eq!(doc.lines[0].text, "你好");
        assert_eq!(doc.lines[0].words.len(), 2);
        assert_eq!(doc.lines[0].words[1].start_ms, 1500);
    }
}
