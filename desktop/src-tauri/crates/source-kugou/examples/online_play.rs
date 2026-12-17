//! 端到端验证：登录态 → 取最高音质直链 → 用真正的播放内核解码。
//!
//! 用法：
//!   cargo run -p source-kugou --example online_play -- state.json 发如雪
//!
//! 注意：`audigo-core` 的 HTTP 源用的是 reqwest::blocking，必须在**非 tokio 线程**
//! 上跑，所以解码放进 std::thread 里，避免和 async 运行时抢线程。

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
    if !state.is_logged_in() {
        return Err("state 里没有登录凭据，先跑 live 示例扫码".into());
    }
    let client = state.client()?;

    let songs = client.search(&keyword, 1, 3).await?;
    let song = songs.first().ok_or("没有搜索结果")?;
    println!("选中: {} / {}", song.title, song.artist);

    let play = client
        .best_play_url(&song.hash, &song.album_audio_id)
        .await?
        .ok_or("没有可用播放地址")?;
    println!(
        "直链: {} ({}kbps {}, {:.2}MB)",
        play.quality.label(),
        play.bitrate / 1000,
        play.ext,
        play.size as f64 / 1_048_576.0
    );

    let url = play.url.clone();
    let url_for_seek = url.clone();
    // 关键：脱离 tokio 运行时，在纯 OS 线程里解码
    let result =
        std::thread::spawn(move || audigo_core::audio::decode_probe_source(&url, 48_000, 40))
            .join()
            .map_err(|_| "解码线程 panic")??;

    println!("解码结果: {result}");

    // 再验一次跳转：Range 请求是否真的生效
    let seek_report = std::thread::spawn(move || -> Result<String, String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut src = audigo_core::http_source::HttpMediaSource::new(&url_for_seek)
            .map_err(|e| e.to_string())?;
        let mut buf = [0u8; 1024];
        src.read(&mut buf).map_err(|e| e.to_string())?;
        let head = String::from_utf8_lossy(&buf[..4]).to_string();

        let mid = src
            .seek(SeekFrom::Start(15_000_000))
            .map_err(|e| e.to_string())?;
        let n = src.read(&mut buf).map_err(|e| e.to_string())?;

        let tail = src.seek(SeekFrom::End(-4096)).map_err(|e| e.to_string())?;
        let m = src.read(&mut buf).map_err(|e| e.to_string())?;

        Ok(format!(
            "头4字节={:?} 跳到{}读{}字节 跳到末尾{}读{}字节",
            head, mid, n, tail, m
        ))
    })
    .join()
    .map_err(|_| "跳转线程 panic")??;

    println!("跳转验证: {seek_report}");
    Ok(())
}
