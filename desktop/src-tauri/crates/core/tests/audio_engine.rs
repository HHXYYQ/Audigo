//! 真机音频链路验证：cpal 打开设备 → symphonia 解码 → 位置推进 → 暂停/跳转/自然结束。
//! 这个测试会真的占用一次音频输出（文件是静音），只验证时序与状态机。

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use audigo_core::audio;

fn write_silent_wav(path: &Path, seconds: u32) {
    let sample_rate: u32 = 44_100;
    let channels: u16 = 2;
    let frames = sample_rate * seconds;
    let data_len = frames * channels as u32 * 2;

    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
    buf.extend_from_slice(&(channels * 2).to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf.resize(buf.len() + data_len as usize, 0);
    std::fs::write(path, buf).unwrap();
}

fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
    let step = Duration::from_millis(50);
    let mut waited = Duration::ZERO;
    while waited < timeout {
        if predicate() {
            return true;
        }
        std::thread::sleep(step);
        waited += step;
    }
    predicate()
}

#[test]
fn engine_plays_pauses_seeks_and_finishes() {
    let dir = std::env::temp_dir().join(format!("audigo-audio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 优先用系统自带 wav（真实编码器产物），避免自造头的兼容性歧义
    let system_wav = Path::new(r"C:\Windows\Media\Alarm01.wav");
    let wav = if system_wav.exists() {
        system_wav.to_path_buf()
    } else {
        let generated = dir.join("engine.wav");
        write_silent_wav(&generated, 4);
        generated
    };
    let hint_duration = 5000;

    let (tx, _rx) = mpsc::channel();
    let player = audio::spawn(tx);
    player.set_volume(60.0);
    player.play(wav.to_string_lossy().to_string(), 42, 0, hint_duration);

    assert!(
        wait_until(
            || player.snapshot().status == "playing",
            Duration::from_secs(3)
        ),
        "引擎应当进入 playing 状态，当前: {:?}",
        player.snapshot().status
    );

    std::thread::sleep(Duration::from_millis(700));
    let advanced = player.snapshot().position_ms;
    let snap = player.snapshot();
    assert!(
        advanced > 300,
        "播放位置应当推进，实际 {advanced}ms，快照: {snap:?}"
    );
    assert_eq!(player.snapshot().track_id, Some(42));

    player.pause();
    assert!(wait_until(
        || player.snapshot().status == "paused",
        Duration::from_secs(1)
    ));
    std::thread::sleep(Duration::from_millis(150));
    let paused_at = player.snapshot().position_ms;
    std::thread::sleep(Duration::from_millis(400));
    let still = player.snapshot().position_ms;
    assert!(
        (still - paused_at).abs() < 120,
        "暂停后位置不应继续走：{paused_at} -> {still}"
    );

    player.resume();
    let landed = player.seek(3000);
    assert!(
        (landed - 3000).abs() < 100,
        "seek 应返回真实落点，实际 {landed}"
    );
    assert!(
        wait_until(
            || player.snapshot().position_ms >= 2900,
            Duration::from_secs(2)
        ),
        "seek 后位置应接近 3000ms，实际 {}",
        player.snapshot().position_ms
    );

    assert!(
        wait_until(
            || player.snapshot().status == "idle",
            Duration::from_secs(4)
        ),
        "播完应当回到 idle，当前: {:?}",
        player.snapshot().status
    );
    assert_eq!(player.snapshot().position_ms, 0);

    let _ = std::fs::remove_dir_all(&dir);
}
