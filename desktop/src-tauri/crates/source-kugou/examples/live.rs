//! 实机验证：设备 / 登录 / 播放地址 / 歌词 / 搜索。
//!
//! 用法：
//!   cargo run -p source-kugou --example live -- state.json
//!   cargo run -p source-kugou --example live -- state.json --register

use std::path::PathBuf;

use source_kugou::{Quality, State};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let state_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "kugou-state.json".to_string());
    let force_register = args.iter().any(|a| a == "--register");

    let mut state = State::load_or_create(&PathBuf::from(&state_path));
    println!(
        "设备: guid={} mid={} dfid={}",
        state.device.guid,
        state.device.mid,
        if state.device.dfid.is_empty() {
            "(未注册)"
        } else {
            &state.device.dfid
        }
    );
    println!(
        "账号: {}",
        if state.is_logged_in() {
            format!("userid={} 已登录", state.userid)
        } else {
            "未登录".to_string()
        }
    );

    let mut client = state.client()?;
    client.debug = args.iter().any(|a| a == "--debug");

    // --qr：只验证扫码登录接口可用（不需要真的扫）
    if args.iter().any(|a| a == "--qr") {
        let key = client.qr_key().await?;
        println!("\n二维码 key: {key}");
        println!("二维码内容: {}", source_kugou::Client::qr_content(&key));
        for _ in 0..3 {
            let st = client.qr_check(&key).await?;
            println!(
                "轮询状态: {} （0 过期 / 1 待扫 / 2 待确认 / 4 成功）",
                st.status
            );
            if st.status != 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        return Ok(());
    }

    if !args.iter().any(|a| a == "--no-register") && (force_register || !client.has_device_id()) {
        let dfid = client.register_device().await?;
        println!("注册设备成功: dfid={dfid}");
        state.device = client.device.clone();
        state.save(&state_path)?;
    }

    if state.is_logged_in() {
        match client.user_detail().await {
            Ok((name, _pic, uid)) => println!("账号信息: {name} (userid={uid})"),
            Err(e) => println!("账号信息获取失败: {e}"),
        }
    }

    let keyword = args.get(2).cloned().unwrap_or_else(|| "发如雪".to_string());
    let songs = client.search(&keyword, 1, 3).await?;
    println!("\n搜索「{keyword}」命中 {} 首", songs.len());
    for s in &songs {
        println!(
            "  {} / {} | {}s | pay={} priv={} | hash={}",
            s.title, s.artist, s.duration_sec, s.pay_type, s.privilege, s.hash
        );
    }

    let Some(song) = songs.first() else {
        println!("没有搜索结果，结束");
        return Ok(());
    };

    println!("\n逐档请求播放地址：");
    for q in [Quality::K128, Quality::K320, Quality::Flac] {
        match client.song_url(&song.hash, &song.album_audio_id, q).await {
            Ok(Some(p)) => println!(
                "  {:<4} → {}kbps {} {:.2}MB {}…",
                q.label(),
                p.bitrate / 1000,
                p.ext,
                p.size as f64 / 1_048_576.0,
                &p.url[..p.url.len().min(72)]
            ),
            Ok(None) => println!("  {:<4} → 无权限/无此音质", q.label()),
            Err(e) => println!("  {:<4} → 失败: {e}", q.label()),
        }
    }

    match client.best_play_url(&song.hash, &song.album_audio_id).await {
        Ok(Some(p)) => println!(
            "\n默认最高音质: {} ({}kbps, {})",
            p.quality.label(),
            p.bitrate / 1000,
            p.ext
        ),
        Ok(None) => println!("\n默认最高音质: 无可用地址"),
        Err(e) => println!("\n默认最高音质: 失败 {e}"),
    }

    match client
        .lyric(
            &song.hash,
            &song.album_audio_id,
            song.duration_sec as u64 * 1000,
        )
        .await
    {
        Ok(Some(text)) => {
            let head: String = text.chars().take(160).collect();
            println!(
                "\n歌词 {} 字符，开头:\n{}",
                text.chars().count(),
                head.replace('\n', "\\n")
            );
        }
        Ok(None) => println!("\n歌词: 无"),
        Err(e) => println!("\n歌词失败: {e}"),
    }

    Ok(())
}
