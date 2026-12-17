//! 探针：逐个调用推荐 / 分类搜索 / 详情 / MV 接口，打印条数与首条字段。
//!
//! `cargo run -p source-kugou --example catalog -- ..\..\probe\rust-state.json`

use source_kugou::State;

fn song_line(s: &source_kugou::SearchSong) -> String {
    format!(
        "{} | {} | {} | hash={} aaid={} {}s cover={}",
        s.title, s.artist, s.album, s.hash, s.album_audio_id, s.duration_sec, s.cover
    )
}

#[tokio::main]
async fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"D:\HJH\YM\Audigo\probe\rust-state.json".into());
    let state = State::load_or_create(std::path::Path::new(&path));
    let mut client = state.client().expect("client");
    client.debug = std::env::var("KUGOU_DEBUG").is_ok();
    if !client.has_device_id() {
        client.register_device().await.expect("register");
    }

    let mut fail = 0;

    match client.daily_recommend().await {
        Ok(v) => {
            println!("[OK]   daily              {} 首", v.len());
            if let Some(s) = v.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] daily              {e}");
        }
    }
    match client.personal_fm().await {
        Ok(v) => {
            println!("[OK]   fm                 {} 首", v.len());
            if let Some(s) = v.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] fm                 {e}");
        }
    }
    match client.ai_recommend().await {
        Ok(v) => {
            println!("[OK]   ai                 {} 首", v.len());
            if let Some(s) = v.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] ai                 {e}");
        }
    }
    match client.new_songs(0, 1, 10).await {
        Ok(v) => {
            println!("[OK]   new_songs          {} 首", v.songs.len());
            if let Some(s) = v.songs.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] new_songs          {e}");
        }
    }
    match client.new_albums(1, 10).await {
        Ok(v) => {
            println!(
                "[OK]   new_albums         total={} {} 张",
                v.total,
                v.items.len()
            );
            if let Some(a) = v.items.first() {
                println!(
                    "       {} | {} | {} | {}",
                    a.name, a.artist, a.album_id, a.publish_date
                );
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] new_albums         {e}");
        }
    }

    // 取一张有歌的专辑：从新碟列表第一张点进去
    if let Ok(page) = client.new_albums(1, 10).await {
        if let Some(a) = page.items.first() {
            match client.album_detail(&a.album_id).await {
                Ok(d) => {
                    println!(
                        "[OK]   album_detail       {} | {} | {} 首",
                        d.name, d.artist, d.song_count
                    );
                }
                Err(e) => {
                    fail += 1;
                    println!("[FAIL] album_detail       {e}");
                }
            }
            match client.album_songs(&a.album_id, 1, 20).await {
                Ok(v) => {
                    println!(
                        "[OK]   album_songs        total={} {} 首",
                        v.total,
                        v.songs.len()
                    );
                    if let Some(s) = v.songs.first() {
                        println!("       {}", song_line(s));
                    }
                }
                Err(e) => {
                    fail += 1;
                    println!("[FAIL] album_songs        {e}");
                }
            }
        }
    }

    // 歌手：对角巷乐队 300264
    match client.artist_detail("300264").await {
        Ok(a) => {
            println!(
                "[OK]   artist_detail      {} | {} | {} 首",
                a.name, a.author_id, a.song_count
            );
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] artist_detail      {e}");
        }
    }
    match client.artist_songs("300264", 1, 10, "hot").await {
        Ok(v) => {
            println!(
                "[OK]   artist_songs       total={} {} 首",
                v.total,
                v.songs.len()
            );
            if let Some(s) = v.songs.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] artist_songs       {e}");
        }
    }

    let gid = "collection_3_1002717860_325_0";
    match client.public_playlist_detail(gid).await {
        Ok(p) => {
            println!(
                "[OK]   playlist_detail    {} | {} | {} 首",
                p.name, p.creator, p.count
            );
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] playlist_detail    {e}");
        }
    }
    match client.public_playlist_songs(gid, 1, 5).await {
        Ok(v) => {
            println!(
                "[OK]   playlist_songs     total={} {} 首",
                v.total,
                v.songs.len()
            );
            if let Some(s) = v.songs.first() {
                println!("       {}", song_line(s));
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] playlist_songs     {e}");
        }
    }

    match client.search_artists("周深", 1, 5).await {
        Ok(v) => {
            println!(
                "[OK]   search_artists     total={} {} 个",
                v.total,
                v.items.len()
            );
            if let Some(a) = v.items.first() {
                println!("       {} | {} | 粉丝 {}", a.name, a.author_id, a.fans);
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] search_artists     {e}");
        }
    }
    match client.search_albums("周深", 1, 5).await {
        Ok(v) => {
            println!(
                "[OK]   search_albums      total={} {} 张",
                v.total,
                v.items.len()
            );
            if let Some(a) = v.items.first() {
                println!("       {} | {} | {}", a.name, a.artist, a.album_id);
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] search_albums      {e}");
        }
    }
    match client.search_playlists("周深", 1, 5).await {
        Ok(v) => {
            println!(
                "[OK]   search_playlists   total={} {} 个",
                v.total,
                v.items.len()
            );
            if let Some(p) = v.items.first() {
                println!(
                    "       {} | {} | {}",
                    p.name, p.global_collection_id, p.creator
                );
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] search_playlists   {e}");
        }
    }
    match client.search_mvs("周深", 1, 5).await {
        Ok(v) => {
            println!(
                "[OK]   search_mvs         total={} {} 个",
                v.total,
                v.items.len()
            );
            if let Some(m) = v.items.first() {
                println!("       {} | {} | {}", m.name, m.mv_hash, m.duration_sec);
            }
        }
        Err(e) => {
            fail += 1;
            println!("[FAIL] search_mvs         {e}");
        }
    }

    match client.hot_search().await {
        Ok(v) => println!("[OK]   hot_search         {:?}", &v[..v.len().min(8)]),
        Err(e) => {
            fail += 1;
            println!("[FAIL] hot_search         {e}");
        }
    }
    match client.search_suggest("周").await {
        Ok(v) => println!("[OK]   suggest            {:?}", &v[..v.len().min(8)]),
        Err(e) => {
            fail += 1;
            println!("[FAIL] suggest            {e}");
        }
    }
    match client.mv_url("C85CFE268EAE644D1FA5BEEEAB85A4E9").await {
        Ok(v) => println!("[OK]   mv_url             {:?}", v),
        Err(e) => {
            fail += 1;
            println!("[FAIL] mv_url             {e}");
        }
    }

    println!("\n== {fail} failed ==");
}
