//! 验证账号收藏（我喜欢）：歌单列表 → 取歌 → 收藏 → 取消收藏。
//!
//! cargo run -p source-kugou --example favorites -- state.json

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

    let state = State::load_or_create(&PathBuf::from(state_path));
    let client = state.client()?;

    if client.auth.is_none() {
        println!("没登录，先在应用里扫码");
        return Ok(());
    }

    let lists = client.user_lists().await?;
    println!("云歌单 {} 个", lists.len());
    for l in &lists {
        println!(
            "  id={:<22} {:<18} {} 首{}",
            l.list_id,
            l.name,
            l.count,
            if l.is_default { "  [默认]" } else { "" }
        );
    }

    let fav_id = client.favorite_list_id().await?;
    println!("我喜欢 listid = {fav_id}");

    let raw = client.list_songs_raw(&fav_id, 1, 2).await?;
    println!(
        "\n原始响应（节选）: {}",
        serde_json::to_string(&raw)
            .unwrap_or_default()
            .chars()
            .take(1200)
            .collect::<String>()
    );

    let first = client.list_songs(&fav_id, 1, 10).await?;
    println!("前 10 首（共 {} 首）:", first.total);
    for s in first.songs.iter().take(3) {
        println!(
            "  {} - {}  hash={}  fileid={}",
            s.song.artist, s.song.title, s.song.hash, s.file_id
        );
    }

    // 找一首用于测试，已在收藏里就跳过写入
    let song = client.search(&keyword, 1, 1).await?.remove(0);
    println!(
        "\n试收藏：{} - {}  hash={}",
        song.artist, song.title, song.hash
    );

    // 全量翻页查重（列表不按收藏时间排，别只看第一页）
    let current_total = client.list_songs(&fav_id, 1, 1).await?.total;
    let pages = (current_total.saturating_sub(1)) / 100 + 1;
    for p in 1..=pages {
        let chunk = client.list_songs(&fav_id, p, 100).await?;
        if let Some(hit) = chunk
            .songs
            .iter()
            .find(|s| s.song.hash.eq_ignore_ascii_case(&song.hash))
        {
            println!(
                "已经在「我喜欢」里（fileid={}），先清掉这个测试残留",
                hit.file_id
            );
            client.remove_song(&fav_id, &hit.file_id).await?;
            println!("已移除，重跑一次即可完整验证");
            return Ok(());
        }
    }

    let add_resp = client.add_song_raw(&fav_id, &song).await?;
    println!(
        "add_song status = {}",
        add_resp.get("status").cloned().unwrap_or_default()
    );
    let file_id = add_resp
        .get("data")
        .and_then(|d| d.get("info"))
        .and_then(|i| i.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("fileid"))
        .map(|x| x.to_string().trim_matches('"').to_string())
        .ok_or("add_song 没回 fileid")?;
    println!("新收藏 fileid = {file_id}");

    // 验证它真的进了列表：翻到最后一页找这个 hash
    let total = client.list_songs(&fav_id, 1, 100).await?.total;
    let last_page = (total.saturating_sub(1)) / 100 + 1;
    let last = client.list_songs(&fav_id, last_page, 100).await?;
    let found = last
        .songs
        .iter()
        .any(|s| s.song.hash.eq_ignore_ascii_case(&song.hash));
    println!("列表共 {total} 首，最后一页能查到这首：{found}");

    client.remove_song(&fav_id, &file_id).await?;
    println!("delete_songs ok");

    let final_page = client.list_songs(&fav_id, 1, 10).await?;
    println!("取消后共 {} 首", final_page.total);
    Ok(())
}
