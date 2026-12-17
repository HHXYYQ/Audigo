//! 调试工具：直接解码一个音频文件的前若干包，用来判断某个文件能不能播。
//! 用法：cargo run --example probe -- "C:\path\to\song.flac"

use std::path::Path;

use audigo_core::audio;

fn main() {
    let path = std::env::args().nth(1).expect("用法: probe <音频文件>");
    println!("文件: {path}");

    let rate = audio::probe_output_rate();
    println!("设备输出采样率: {rate}");

    match audio::decode_probe(Path::new(&path), rate, 3) {
        Ok(info) => println!("解码成功: {info}"),
        Err(err) => println!("解码失败: {err}"),
    }
}
