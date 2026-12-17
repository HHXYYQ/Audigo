//! 调试工具：不开界面把一个目录扫进指定 SQLite，用来验证曲库层。
//! 用法：cargo run --example seed -- "D:\Music" "%APPDATA%\com.audigo.player\library.db"

use std::path::Path;

use audigo_core::{db::Db, scan};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("用法: seed <音乐目录> <db 路径>");
    let db_path = std::env::args()
        .nth(2)
        .expect("用法: seed <音乐目录> <db 路径>");

    let mut db = Db::open(Path::new(&db_path)).expect("打开数据库失败");
    let stats = scan::scan(&[dir], &mut db, |progress| {
        if progress.phase == "done" || progress.done % 200 == 0 {
            println!("{} {}/{}", progress.phase, progress.done, progress.total);
        }
    })
    .expect("扫描失败");

    println!(
        "完成：新增 {} / 更新 {} / 跳过 {} / 共 {}",
        stats.added, stats.updated, stats.skipped, stats.total
    );
    println!("库内曲目数：{}", db.count().unwrap());
}
