use std::path::Path;

use audigo_core::{db::Db, lyrics, scan};

fn write_wav(path: &Path, seconds: u32) {
    let sample_rate: u32 = 44_100;
    let channels: u16 = 1;
    let bits: u16 = 16;
    let frames = sample_rate * seconds;
    let data_len = frames * 2;

    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&bits.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf.resize(buf.len() + data_len as usize, 0);
    std::fs::write(path, buf).unwrap();
}

#[test]
fn scan_index_lyrics_pipeline() {
    let dir = std::env::temp_dir().join(format!("audigo-pipeline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let audio = dir.join("01. 测试歌手 - 测试歌名.wav");
    write_wav(&audio, 2);
    std::fs::write(
        dir.join("01. 测试歌手 - 测试歌名.lrc"),
        "[1000,2000]<0,400,0>逐<400,400,0>字\n[3000,1000]<0,1000,0>普通句\n",
    )
    .unwrap();

    let mut db = Db::open(&dir.join("library.db")).unwrap();
    let dirs = vec![dir.to_string_lossy().to_string()];

    let first = scan::scan(&dirs, &mut db, |_| {}).unwrap();
    assert_eq!(first.total, 1, "应当发现 1 个音频文件");
    assert_eq!(first.added, 1);
    assert_eq!(db.count().unwrap(), 1);

    let page = db.page(0, 10, "title").unwrap();
    let track = &page.items[0];
    assert_eq!(track.title, "测试歌名", "无标签时应从文件名推断");
    assert_eq!(track.artist, "未知歌手");
    assert!(track.duration_ms >= 1800, "时长应接近 2 秒");
    assert_eq!(track.format.as_deref(), Some("wav"));

    assert_eq!(db.search("测试", 10).unwrap().len(), 1);
    assert_eq!(db.duration_of(track.id).unwrap(), track.duration_ms);
    assert!(db.path_of(track.id).unwrap().is_some());

    // 第二次扫描应当跳过未变更的文件
    let second = scan::scan(&dirs, &mut db, |_| {}).unwrap();
    assert_eq!(second.skipped, 1);
    assert_eq!(second.added, 0);

    let doc = lyrics::load_for_audio(&audio).expect("同名 lrc 应当被读到");
    assert_eq!(doc.lines.len(), 2);
    assert_eq!(doc.lines[0].text, "逐字");
    assert_eq!(doc.lines[0].words.len(), 2);
    assert_eq!(doc.lines[0].words[1].start_ms, 1400);
    assert_eq!(doc.lines[1].text, "普通句");

    // 标准 LRC 单独验证（不与逐字格式混写）
    let plain = lyrics::parse("[00:01.00]第一句\n[00:03.50]第二句\n");
    assert_eq!(plain.lines.len(), 2);
    assert_eq!(plain.lines[1].start_ms, 3500);
    assert!(plain.lines[0].end_ms >= plain.lines[0].start_ms);

    let _ = std::fs::remove_dir_all(&dir);
}
