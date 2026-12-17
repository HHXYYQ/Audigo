# source-kugou

AudiGo 的酷狗概念版（lite）音源实现，纯 Rust，不依赖 Node。

## 覆盖范围

| 能力 | 接口 | 状态 |
| --- | --- | --- |
| 设备注册（拿 dfid） | `POST /risk/v3/r_register_dev` | ✅ 实测通过 |
| 扫码登录 | `/v2/qrcode`、`/v2/get_userinfo_qrcode` | ✅ 实测通过 |
| 账号信息 | `POST /v3/get_my_info` | ✅ 昵称/头像 |
| 播放地址 | `GET /v5/url` | ✅ 128 / 320 / flac 全通 |
| 歌词 | `/v1/search` → `/download` | ✅ 逐字 KRC |
| 搜索 | `GET /v2/search/song` | ✅ |
| 每日畅听 VIP | `POST /youth/v1/ad/play_report` | ✅ 每次 3 小时 |

未覆盖：发现页、排行榜、歌单读写、收藏、播放历史上报。这些在后续迭代里加，接口参数已经在 `docs/音源接口实测.md` 里记着。

## 用法

```rust
use source_kugou::{Quality, State};

let state = State::load_or_create(std::path::Path::new("kugou.json"));
let mut client = state.client()?;

// 扫码登录（产品里必须先登录，播放地址才不受匿名设备校验限制）
let key = client.qr_key().await?;
println!("{}", source_kugou::Client::qr_content(&key)); // 前端渲染成二维码
loop {
    let st = client.qr_check(&key).await?;
    if st.status == 4 {
        client.login(st.token.unwrap(), st.userid);
        break;
    }
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
}

// 设备注册是尽力而为：失败不影响已登录用户播放
if !client.has_device_id() {
    let _ = client.register_device().await;
}

// 播放：默认最高音质优先
let song = client.search("发如雪", 1, 5).await?.remove(0);
let play = client.best_play_url(&song.hash, &song.album_audio_id).await?.unwrap();
assert_eq!(play.quality, Quality::Flac);
```

## 音质策略

`Quality::chain()` 固定返回 `[Flac, K320, K128]`，`best_play_url` 逐个试，第一个拿到的就是最高可用音质。

请求 flac 但账号没有权益时，酷狗会**静默降级**成 128K MP3。所以缓存命名要用 `PlayUrl::quality`（由 `extName` + `bitRate` 反推的真实音质），不能用请求的音质。

## 三个必须知道的坑

1. **匿名请求会被设备校验拦死。** 未登录且没有 dfid 时，`/song/url` 对全站歌曲返回 `20028 本次请求需要验证`。但**带有效 token 的请求不受此限**，所以正确流程是「先登录、再播放」，设备注册只做尽力而为。

2. **MID 是双重 MD5。** `mid = calculateMid(MD5(guid))`，且 `KUGOU_API_GUID` Cookie 里放的是 `MD5(guid)`，不是原始 UUID。派生错会导致签名校验失败。

3. **`/song/url` 的响应是顶层对象**，`url`、`bitRate`、`extName` 都在第一层，没有 `data` 包装。

另：`/register/dev` 有频率限制，超了会对任何 guid 都返回空 `data`，`Set-Cookie` 是 `dfid=undefined`。这是上游限流，不是实现错误。

## 验证

```bash
cargo test -p source-kugou
cargo run -p source-kugou --example live -- state.json        # 实机跑一遍
cargo run -p source-kugou --example live -- state.json --qr   # 只验扫码接口
```

`State` 是一个 JSON 文件，包含设备身份、token、userid、VIP 到期时间，全部只落本机。
