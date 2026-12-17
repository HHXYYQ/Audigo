//! 云歌单小工具：查一首歌、把它从歌单里删掉。
//!
//! cargo run -p source-kugou --example playlist -- state.json Y <hash>
//! 不带 hash 时只打印歌单信息。

use std::path::PathBuf;

use source_kugou::State;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let state_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "kugou-state.json".to_string());
    let key = args.get(2).cloned().unwrap_or_else(|| "Y".to_string());
    let hash = args.get(3).cloned().unwrap_or_default();

    let state = State::load_or_create(&PathBuf::from(state_path));
    let client = state.client()?;
    if client.auth.is_none() {
        println!("没登录，先在应用里扫码");
        return Ok(());
    }

    let lists = client.user_lists().await?;
    let list = lists
        .iter()
        .find(|l| l.list_id == key || l.name.contains(&key))
        .ok_or("账号里找不到这个歌单")?;
    println!(
        "歌单：{}  id={}  {} 首",
        list.name, list.list_id, list.count
    );

    let first = client.list_songs(&list.list_id, 1, 5).await?;
    for s in &first.songs {
        println!(
            "  {} - {}  hash={}  fileid={}",
            s.song.artist, s.song.title, s.song.hash, s.file_id
        );
    }
    if hash.is_empty() {
        return Ok(());
    }

    let total = client.list_songs(&list.list_id, 1, 1).await?.total;
    let pages = (total.saturating_sub(1)) / 100 + 1;
    println!("\n在 {} 页里找 hash={hash}", pages);
    for p in 1..=pages {
        let chunk = client.list_songs(&list.list_id, p, 100).await?;
        if let Some(hit) = chunk
            .songs
            .iter()
            .find(|s| s.song.hash.eq_ignore_ascii_case(&hash))
        {
            println!(
                "第 {p} 页找到：{} - {}  fileid={}",
                hit.song.artist, hit.song.title, hit.file_id
            );
            client.remove_song(&list.list_id, &hit.file_id).await?;
            println!("已从「{}」移除", list.name);
            return Ok(());
        }
    }
    println!("这个歌单里没有这首");
    Ok(())
}
