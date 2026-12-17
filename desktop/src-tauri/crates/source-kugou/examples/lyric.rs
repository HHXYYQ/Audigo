//! 验证在线歌词：搜索 → 取 KRC → 解析成 LyricDoc。
//!
//! 用法：
//!   cargo run -p source-kugou --example lyric -- state.json 发如雪

use std::path::PathBuf;

use source_kugou::State;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let state_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "kugou-state.json".to_string());
    let keyword = args.get(2).cloned().unwrap_or_else(|| "发如雪".to_string());

    let state = State::load_or_create(&PathBuf::from(&state_path));
    let client = state.client()?;

    let songs = client.search(&keyword, 1, 3).await?;
    let song = songs.first().ok_or("没有搜索结果")?;
    println!("选中: {} / {} ({})", song.title, song.artist, song.hash);

    let started = std::time::Instant::now();
    let raw = client
        .lyric(
            &song.hash,
            &song.album_audio_id,
            song.duration_sec as u64 * 1000,
        )
        .await?
        .ok_or("没有歌词")?;
    println!(
        "KRC 原文 {} 字符，耗时 {}ms",
        raw.chars().count(),
        started.elapsed().as_millis()
    );
    println!(
        "头 160 字符: {:?}",
        raw.chars().take(160).collect::<String>()
    );

    let doc = audigo_core::lyrics::parse(&raw);
    let with_words = doc.lines.iter().filter(|l| !l.words.is_empty()).count();
    println!(
        "解析结果: {} 行，其中 {} 行带逐字时间轴",
        doc.lines.len(),
        with_words
    );
    for line in doc.lines.iter().take(4) {
        println!(
            "  {:>7}ms +{:>5}ms  {:>3} 字 → {}",
            line.start_ms,
            line.end_ms - line.start_ms,
            line.words.len(),
            line.text
        );
    }
    Ok(())
}
