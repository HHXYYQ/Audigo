# AudiGo Desktop（Tauri 2 + Vue 3）

把原来的 Flutter/Dart 版本（已从仓库移除）重写为 **Rust 内核 + Web 界面**：

- 界面：Vue 3.5 + TypeScript + Vite（构建产物约 288 KB JS）
- 外壳：Tauri 2.13（Windows 上单个 `audigo.exe`，约 9.0 MB）
- 内核：独立 crate `audigo-core`，不含任何 tauri 依赖
- 音源：独立 crate `source-kugou`，纯 Rust 实现酷狗概念版（无 Node 子进程）
- 音频：cpal 输出 + symphonia 解码（mp3 / flac / wav / m4a / aac / ogg / opus），本地文件与 HTTP 直链同一套解码路径
- 曲库：SQLite（rusqlite bundled，WAL），标签读取用 lofty
- 歌词：同名 `.lrc`，支持标准 LRC 与逐字（KRC 风格 `[start,dur]<off,dur,0>字`）

## 开发

```powershell
pnpm install
pnpm dev          # 纯浏览器预览，走 MockApi（186 首假数据），不需要 Rust
pnpm tauri dev    # 真实桌面端，走 Rust 内核
pnpm build        # 前端产物到 dist/
pnpm tauri build  # 发布版 + NSIS 安装器（本次用 --no-bundle 只出 exe）
pnpm app:build:portable  # 免安装 exe，数据写用户目录，不跟 exe 走
```

要求：Node 20+ / pnpm 10+ / Rust 1.90+ / VS Build Tools 2022（C++ 工作负载）/ WebView2 运行时。

## 分层

```
Vue 组件  →  src/api/contract.ts（唯一契约）
                ├── tauri.ts   invoke + listen
                └── mock.ts    浏览器里同构实现（含假音源）
                        ↓
src-tauri/src/commands.rs   本地曲库 / 播放 / 窗口
src-tauri/src/kugou.rs      音源 IPC：登录、搜索、取直链、领畅听、手机号登录、云歌单管理
src-tauri/src/catalog.rs    推荐、新歌新碟、专辑/歌手/歌单、分类搜索、MV
src-tauri/src/extra.rs      云端用户数据、歌手专辑/MV、歌单发现、歌曲信息/MV 详情
src-tauri/src/downloads.rs  下载任务、进度事件、下载库
                        ↓
crates/core（纯 Rust，可单测）
  audio.rs       cpal + symphonia，独立音频线程 + 线性重采样
  http_source.rs 在线流：Range 请求 + 跳转，不整首下载
  db.rs          SQLite schema / 分页 / 搜索 / 播放计数
  scan.rs        两阶段扫描（discover / parse），增量跳过
  lyrics.rs      LRC / 逐字解析
  tags.rs        lofty 读标签，失败退回文件名
  settings.rs    JSON 配置

crates/source-kugou（纯 Rust，可单测）
  sign.rs / crypto.rs / device.rs   签名、AES/RSA、设备指纹
  api.rs                            设备注册 / 扫码登录 / /v5/url / 歌词 / 搜索 / 云歌单增删改
  api_catalog.rs                    推荐 / 新歌新碟 / 专辑 / 歌手 / 歌单 / 分类搜索 / MV
  api_extra.rs                      云端历史 / 听歌排行 / 关注 / 已购 / 歌单分类 / 歌曲高潮 / 更多版本 / 音质 / MV 详情
  api_login.rs                      短信验证码与手机号登录
  state.rs                          凭据落本机 kugou.json
```

`core` 里没有一行 `use tauri::*`，所以它可以直接 `cargo test`，将来也能被 CLI 或移动端复用。

### 共享 UI 组件

页面统一使用 `components/base` 下的组件，避免每页各写一套样式：

- `PageView`：统一页面滚动、左右留白和内容最大宽度；账号页、设置页用 `narrow`
- `PageHeader`：页面 eyebrow、标题、描述和右侧操作区，操作区支持换行
- `BackLink`：详情页统一返回按钮
- `AppButton`：primary / secondary / ghost / text / soft / hero 六种场景，统一高度、圆角和 loading
- `MediaCard`：歌单、专辑、MV 统一封面卡，支持播放数、左侧/右侧角标、MV 标记和 16:9 视频卡
- `ArtistChip`：歌手头像入口，支持 `sm / md / lg` 和副标题
- `FilterChips`：歌单分类标签
- `SegmentedControl`：设置页主题、音质等互斥选项
- `TabBar`：歌手页 Tab、排序切换和右侧播放队列，支持计数角标
- `LoadMore`：列表加载更多与到底提示
- `StatusPanel`：加载、错误、空态三合一，支持自定义图标
- `StatGrid`：账号页云端统计
- `SectionHeader`：支持右侧 `actions` 插槽和紧凑模式

搜索页、本地音乐/下载页、首页卡片、播放器操作按钮、歌曲信息弹窗和通用对话框均已复用上述组件；其中搜索页保留固定搜索头部，播放器保留沉浸式布局，酷狗登录弹窗保留官方白底样式。

## 已实现

- 本地文件夹扫描（增量、进度推送）、分页排序（最近添加 / 标题 / 歌手 / 播放最多）、关键字搜索
- 播放 / 暂停 / 继续 / 拖动进度 / 音量 / 静音 / 上一首下一首 / 队列 / 单曲循环 / 随机
- 逐字歌词滚动、沉浸播放页、右侧队列与歌词面板
- 酷狗概念版风格的深色主题（近黑底 + 品牌蓝 `#00a6ff`），亮色主题变量已备好
- 设置持久化（`%APPDATA%\com.audigo.player\settings.json`，免安装版和安装版共用）
- 无边框窗口 + 自绘标题栏、桌面歌词置顶窗口、真正嵌进任务栏的任务栏歌词子窗口
  - 两个歌词窗口都在 `tauri.conf.json` 里**预先声明并隐藏**，开关只做 show/hide。
    运行期用 `WebviewWindowBuilder` 现建的窗口，WebView2 会一直停在 `about:blank`
    （`index.html`、`index.html#/overlay`、站点根三种 url 都试过），所以改成预声明。
  - 窗口没有独立 URL，靠 label（`lyrics-overlay` / `lyrics-taskbar`）在前端切 `/overlay`、`/taskbar` 路由，见 `src/main.ts`。
  - 桌面歌词默认停在任务栏上方居中，默认透明（免抠）；鼠标悬浮到歌词文字时出现深色实底卡片，移出立即恢复透明；按住歌词文字或卡片任意位置都能拖动，重新开关窗口会回到默认位置，并重新补 `WS_EX_TOPMOST`。
  - 任务栏歌词不是浮条，而是用 Win32 `FindWindowW("Shell_TrayWnd") + SetParent` 真正挂成任务栏的子窗口（`src-tauri/src/taskbar_embed.rs`）：`WS_CHILD`、透明背景、鼠标穿透，宽 720、高取任务栏客户区（实测 48px），贴在任务栏左端 `x=12, y=0`。挂载失败才回退到工作区底部居中的浮条。
  - 内嵌窗口额外做 `WM_NCHITTEST -> HTTRANSPARENT` 子类化并 `EnableWindow(false)`，再用 WebView2 的 `SetDefaultBackgroundColor(A=0)` 清掉白底；这样鼠标点歌词区域仍然命中 `Shell_TrayWnd`。
  - 启动时按 `settings.json` 里的开关自动恢复两个歌词窗口；透明窗口必须把 `html` 自身的背景也清掉，否则会留下黑底。
- 整曲结束由内核推 `idle` 事件，前端自动切下一首
- **在线音源（酷狗概念版）**：扫码登录、账号页、在线搜索、直接播放
  - 播放默认最高音质优先：`flac → 320 → 128`，取不到自动降级
  - 播放地址走 HTTP Range 流式解码，flac 不用先下完（30MB 的歌点开就响）
  - 登录成功后自动领畅听时长；启动、播放取地址、试听重试时，剩余不足 1 小时会再补领（每次 3 小时，按 `award_vip_hour` 累加）
  - 凭据只落本机 `%APPDATA%\com.audigo.player\kugou.json`
- **在线歌词**：KRC 逐字时间轴解析成 `LyricDoc`，本地/在线共用同一套滚动、高亮和桌面歌词
  - 歌词按曲目 id 取（在线曲目是负数 id），所以独立窗口的桌面歌词也能显示
  - 切歌有竞态保护，慢返回的旧歌词不会盖住新歌
- **发现页 + 排行榜**：首页 Hero 用每日推荐（取不到才退回飙升榜前 5 首），发现页是榜单卡片墙
  - Rust 侧 `kugou_ranks` / `kugou_rank_songs` 走老 v3 接口（`mobilecdn.kugou.com`，无需签名，必须 http）
  - `/rank/:id` 详情页：头图、更新频率、简介、播放全部；每页 100 首，按接口 `total` 决定「加载更多」
  - 榜单里点开的歌同样登记进歌词 catalog，桌面歌词也能反查到
  - v3 列表只给 21 个风格榜，TOP500 / 飙升 / 新歌 / 内地这四个主榜要前端补元信息，封面取榜内第一首的专辑图
- **账号收藏（我喜欢）**：红心直接写到酷狗账号，换电脑登录同一账号还在
  - `kugou_favorite_add/remove` 走云歌单接口；红心状态按 `hash` 存，不信每次会话重排的负数 id
  - 启动时拉一遍账号收藏的 hash（最多 1000 首），列表里的红心才和账号一致
  - 「我的收藏」页读账号「我喜欢」，分页 100/页，可播放全部、批量下载已加载；收藏后即时插入列表并 +1
  - 取消收藏时接口只认 `fileid`：优先用缓存，查不到就按页翻（收藏列表不按时间排序）
- **账号入口 + 登录弹窗 + 歌单选择**
  - 账号头像在标题栏右上角；未登录点「登录」直接弹手机号 / 扫码切换弹窗，不跳账号页
  - 弹窗按酷狗官方登录框结构重做：白底、手机号默认、发送验证码、登录按钮、扫码切换、账号选择列表；外层仍用 Reka UI Dialog 处理焦点锁定 / Esc / 点遮罩关闭
  - 已登录点头像弹菜单：账号主页 / 退出登录
  - 「我的收藏」页顶部有歌单下拉，能切到账号里任意云歌单（Y、抖音热歌等），标题跟着变
  - 曲目右键「收藏到歌单…」或播放栏歌单按钮：弹层列出全部云歌单，「我喜欢」固定第一并标红心
  - 歌单管理：收藏页可新建 / 重命名 / 删除云歌单，删除需二次确认；「我喜欢」「默认收藏」是系统歌单，不允许改名或删除
  - 查看自建歌单时，曲目右键多一项「从当前歌单移除」；移除后列表和歌单计数即时更新
  - 收藏页可批量下载当前已加载的歌曲，两路并发；超过 20 首需再点一次确认，已下载的自动跳过
  - 歌单封面在 `c1.kgimg.com` 上，证书链在 WebView2 里握手失败，统一换成同路径的 `imge.kugou.com`
- **播放历史 / 最近播放**
  - 播到 5 秒以上才记一条（`play_history` 表，本机和在线都记，同一首只更新时间并累加次数）
  - 在线曲目存 `hash + album_audio_id` 快照，重启后照样能播、能取歌词、能收藏
  - 「最近播放」按「今天 / 昨天 / 更早」分组，可播放全部、清空记录
  - 首页顶部多一块「继续听」，直接接着最近 5 首
- **推荐与发现**
  - 首页 Hero 用「每日推荐」（30 首），拿不到才退回飙升榜；下面四张模式卡：每日推荐 / 私人 FM / AI 推荐 / 歌单广场
  - 「每日推荐」卡进入独立歌单页 `/daily`：封面、总曲目、播放全部、换一批、完整 TrackList
  - 私人 FM 一批 5 首，播到队尾自动再取一批；手动点歌退出 FM
  - 新歌速递横向卡（10–12 首）和新碟上架横向卡（点开进专辑详情）
  - 搜索页只保留在线曲库，固定分歌曲/歌手/专辑/歌单/MV 五个 Tab，带热搜、联想下拉和搜索历史（localStorage）；本地文件只在「本地音乐」页显示
  - 新增专辑、歌手、公开歌单详情页，列表里的歌手/专辑名可点击跳转
  - MV 搜索与内置播放：先缓存到本机再走 asset 协议（WebView2 不允许 `<video>` 直接加载远程 URL），MV 详情补简介、播放数、发布时间
- **歌单广场**
  - 侧栏「歌单广场」/`/discover`：推荐、场景、语种、风格、心情、年代等分类标签，默认展示 12 个常用场景，可展开全部
  - 分类歌单分页「加载更多」；页底另有主题歌单、音效歌单、热门歌手三块，后端返回空时自动隐藏
  - 公开歌单详情页底部加载「相似歌单」，空结果不占位
- **歌手页完整度**
  - 歌手页拆成「热门歌曲 / 专辑 / MV」三个 Tab；热门/最新排序保留在歌曲 Tab
  - 专辑和 MV 都支持分页加载；MV 卡带 `mvId`、标题、歌手、封面跳到 `/mv/:hash`，详情页可直接播放
  - 登录后可关注/取消关注歌手，按钮状态从账号关注列表读取；歌手头像统一换到 `imge.kugou.com` 同路径解决 WebView2 证书问题
- **云端用户数据**
  - 账号页新增「云端数据」卡：累计听歌、关注歌手数、已购单曲、已购专辑
  - 最近云端听歌、继续播放、累计听歌排行三个 TrackList，最多各 8 首；关注歌手头像横排，点击进歌手页
  - 右上角刷新按钮统一重拉；接口返回空时显示空态或隐藏区块，不伪造数据
  - 听歌排行默认取累计榜（周榜当前账号为空），云端历史与累计榜都能直接播放
- **歌曲信息 / 播放器增强**
  - 在线歌曲右键「歌曲信息 / 更多版本」打开全局弹窗：封面、标题、歌手、专辑、可播/VIP 音质标签
  - 高潮片段：显示起止时间，「跳到高潮」会播放当前歌并 seek 到 `startMs`
  - 音质权益：展示 128/320/无损/Hi-Res/蝰蛇/多轨等档位、文件大小和当前可播档位
  - 更多版本：拉同曲不同版本（Live、粤语、片段等），点击直接切到该版本播放
  - 路由切换自动关闭歌曲信息弹窗，避免弹窗跨页残留
- **下载 / 离线**
  - 右键歌曲或播放栏可下载，默认最高音质；后台流式写 `.part`，每 512KB 推进度
  - 下载目录可在设置里改，只影响之后的新下载；下载页支持一键清空全部文件和记录
  - 下载管理页有进度条、播放、在文件夹中显示、删除；记录落 SQLite `downloads` 表
- **播放缓存**
  - 在线播放默认边听边缓存到 `%APPDATA%\com.audigo.player\audio-cache`，完整听完的文件下次直接本地读，断网也能重播
  - 音频缓存上限可在设置里选 128 / 256 / 512 / 1024 / 2048 MB；超出按修改时间淘汰最旧文件
  - 设置页可看音频 / MV 缓存占用，一键清空（清空会同时删音频和 MV 缓存）；关闭缓存开关后不再写新文件，已有缓存保留
- **音质与播放行为**
  - 在线音质可选「无损优先 / 320K 优先 / 128K」，取不到高音质自动向下降级，下载也按同一优先级
  - 「自动下一首」可关闭；关闭后正常队列播完停住，单曲循环仍按用户选择继续
- **账号资料与登录弹窗**
  - 账号页显示真实头像（老登录态缺头像时启动自动补拉 `user_detail` 并落盘）
  - 登录入口改为标题栏弹窗：扫码登录 / 手机号登录两个 Tab 直接切换，手机号含 11 位校验和 60 秒倒计时
  - 账号页在未登录时只保留「登录酷狗概念版」按钮，点击同样打开弹窗，不再在页面里铺二维码
  - 手机号登录已打通签名链路（AES-256 `params` + 右补零 RSA `pk`）；发码走 `/v8/send_mobile_code`（脱敏 `mobile` + 加密 `params`）
  - 手机号绑定多个账号时：本机有登录记录就自动沿用；新设备没有记录就列出候选账号让用户选一次，只有一个账号时直接登录，不再强制扫码
  - 概念版是客户端，不是账号类型；`get_my_info` 没有官方“概念版”标记。手机号多账号选择会显示账号昵称 / 用户名，避免默认落到普通酷狗账号
  - 验证码过期 / 错误 / 签名失败都会翻成中文提示
- **全局媒体键**
  - 注册 MediaPlayPause / Next / Previous / Stop，统一转成 `media://action`
  - `media_keys_status` 可查注册状态；物理按键仍建议人工按一次验收
- **系统托盘 / 关闭行为 / 启动最小化**
  - 托盘菜单：显示主窗口、播放 / 暂停、上一首、下一首、显示 / 隐藏桌面歌词、显示 / 隐藏任务栏歌词、退出
  - 关闭窗口支持「每次询问 / 最小化到系统托盘 / 直接退出」，设置页即时生效
  - 「启动时最小化」开关；主窗口先隐藏，Rust setup 按设置决定是否显示，避免启动闪窗
  - 设置加载增加重试，隐藏启动时不会把配置悄悄回落到默认值

## 还没做

- 封面提取（本地曲目仍是渐变占位图；在线曲目和 MV 已能显示 CDN 封面）
- SMTC 系统媒体控制、均衡器
- 手机号登录的真实链路验收；媒体键物理按键验收
- `assetProtocol` 的 scope 目前是 `$APPDATA/**`，后续可以收紧到 `mv-cache` 和 `downloads`
- 评论体系按产品范围排除，本轮不接入歌曲/歌单/专辑评论

## 测试

```powershell
cd src-tauri
cargo test -p audigo-core
cargo test -p source-kugou
# 实机验证在线播放（需要已登录的 state.json）
cargo run -p source-kugou --example online_play -- ..\probe\rust-state.json 发如雪
# 只验歌词：搜索 → 取 KRC → 解析成 LyricDoc
cargo run -p source-kugou --example lyric -- ..\probe\rust-state.json 发如雪
# 只验榜单：列表 + TOP500 前 5 首 + 第一首直链
cargo run -p source-kugou --example ranks -- ..\probe\rust-state.json
# 推荐 / 新歌新碟 / 专辑 / 歌手 / 歌单 / 分类搜索 / MV 全量探针
cargo run -q -p source-kugou --example catalog -- ..\probe\rust-state.json
# 只验收藏：「我喜欢」歌单 → 取歌 → 收藏 → 取消（跑完会还原，不留测试数据）
cargo run -p source-kugou --example favorites -- ..\probe\rust-state.json 发如雪
# 云歌单工具：打印某个歌单；带 hash 时从歌单里删掉它
cargo run -p source-kugou --example playlist -- ..\probe\rust-state.json Y
```

- `tests/pipeline.rs`：造 WAV + 同名 LRC → 扫描入库 → 分页/搜索/时长 → 二次扫描跳过 → 歌词解析
- `tests/audio_engine.rs`：真实打开音频设备，验证位置推进、暂停不前进、seek、自然结束回到 idle
- `source-kugou` 单测：签名形状、MID 双重 MD5 与服务端下发值一致

## 界面自动验证

Tauri 裸 exe 不在系统桌面自动化的应用清单里，点不到。用 WebView2 自带的调试端口更省事：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
Start-Process .\src-tauri\target\release\audigo.exe
cd ..\probe
node cdp.mjs list                              # 看有哪些页面
node cdp.mjs eval "document.title"             # 在页面里跑 JS
node cdp.mjs shot ..\docs\screenshots\a.png    # 直接截图（不用 PrintWindow）
node act.mjs 1280 "location.hash='#/player'"   # 按窗口宽度挑页面：主窗口 1280、桌面歌词 880
```

驱动点击就是在页面里 `dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`，
比模拟系统鼠标稳，也不抢前台。

**注意**：桌面歌词和任务栏歌词各是一个窗口，`/json` 里会有三个 `AudiGo` 页面，标题和 URL 前缀都一样。
按 `innerWidth` / URL hash 区分（主窗口 1280、桌面歌词 880、任务栏歌词 720×48），否则容易把主窗口当成歌词窗口操作。

## 打包体积参考

| 产物 | 大小 |
| --- | --- |
| `audigo.exe` | 8.7 MB |
| 前端 dist（未压缩） | ~200 KB JS（入口 chunk） |
| 原 Flutter 版 Release 目录 | 45.6 MB（含 flutter_windows.dll 20.3 MB + libmpv 14.8 MB） |

单文件运行的前提是系统已装 WebView2 运行时（Win10 1803+ / Win11 默认自带）。
音源没有额外运行时：不需要 Node，也不需要 `.dll` 插件。

## 免安装版

```powershell
cd desktop
pnpm app:build:portable
```

产物是 `src-tauri\target\release\audigo.exe`，没有 NSIS 安装器。
它和安装版使用同一套用户目录，不把数据写在 exe 旁边：

```
%APPDATA%\com.audigo.player\
  settings.json
  library.db
  kugou.json
  downloads\
  audio-cache\
  mv-cache\

%LOCALAPPDATA%\com.audigo.player\
  EBWebView\        # localStorage / WebView2 缓存
```

因此：

- 把 exe 移到别的文件夹，账号、设置、曲库、缓存都还在。
- 覆盖安装新版本，数据也不受影响。
- 只有换 Windows 用户或换电脑才需要重新登录；要迁移就复制上面两个目录。
- exe 放哪都行，数据不依赖 exe 所在目录的写权限。

如果之前用过把数据放在 `AudiGoData` 的旧便携版，新版不会自动读取它；
要沿用登录态，把旧 `AudiGoData\kugou.json` 复制到
`%APPDATA%\com.audigo.player\kugou.json` 即可。
