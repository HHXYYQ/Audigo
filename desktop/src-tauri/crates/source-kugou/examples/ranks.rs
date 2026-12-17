//! 验证榜单接口：列表 + 某个榜的歌。
//!
//! cargo run -p source-kugou --example ranks -- state.json

use std::path::PathBuf;

use source_kugou::State;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let state_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "kugou-state.json".to_string());

    let state = State::load_or_create(&PathBuf::from(state_path));
    let client = state.client()?;

    let ranks = client.rank_list().await?;
    println!("榜单 {} 个", ranks.len());
    for r in ranks.iter().take(5) {
        println!("  {:<7} {}  [{}]  {}", r.rank_id, r.name, r.update, r.cover);
    }

    let page = client.rank_songs(8888, 1, 5).await?;
    let songs = &page.songs;
    println!("TOP500 前 5 首（共 {} 首）:", page.total);
    for s in songs {
        println!(
            "  {} - {}  {}s  hash={}  aaid={}  cover={}",
            s.artist, s.title, s.duration_sec, s.hash, s.album_audio_id, s.cover
        );
    }

    // 榜单里的 hash 也要能直接换到直链，否则接进 UI 播放会空
    if let Some(first) = songs.first() {
        let play = client
            .best_play_url(&first.hash, &first.album_audio_id)
            .await?;
        match play {
            Some(p) => println!(
                "第一首直链: {} {}kbps {:.1}MB",
                p.quality.label(),
                p.bitrate / 1000,
                p.size as f64 / 1_048_576.0
            ),
            None => println!("第一首没有可用直链"),
        }
    }
    Ok(())
}
