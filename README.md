# 拾音 (AudiGo)

让声音随行。基于**酷狗概念版**的第三方桌面端音乐播放器，使用 Tauri 2 + Vue 3 + Rust 构建，当前支持 Windows。

> **声明**：本项目仅为学习研究用途的个人音乐播放器客户端，不存储任何音乐资源，所有歌曲数据均来自公开接口。请支持正版音乐。如有侵权请联系删除。

## 功能特性

- 在线播放：每日推荐、歌单广场、榜单/新歌/新碟、最近播放
- 搜索：歌曲 / 歌手 / 专辑 / 歌单 / MV 综合搜索
- 逐字歌词：桌面歌词 / 任务栏歌词（二选一），卡拉OK式逐字高亮（KRC 支持）
- 本地音乐：本地曲库扫描索引与播放
- 音质分级：无损 / 320K / 128K 自动降级，音质徽章实时显示
- 音频输出：系统默认设备或 WASAPI 独占（绕过系统混音）
- 离线增强：在线歌曲边听边缓存（听完整首走本地）、歌词本地缓存
- 下载管理：在线歌曲下载到本地
- 账号登录：手机验证码 / 二维码扫码登录，登录后同步酷狗「我喜欢」与自建歌单（支持收藏、新建、改名、删除歌单）
- 畅听权益：每天自动领取概念版青年 VIP 时长（每次约 3 小时，不足 1 小时自动续领），账号页也可手动领取
- 其他：播放历史、收藏夹管理、播放会话记忆（重启恢复上次曲目和进度）、深色/浅色/跟随系统主题、任务栏托盘

## 数据接口说明

本项目**不需要额外部署后端服务**。酷狗概念版的接口调用（设备注册、扫码登录、请求签名、AES/RSA 加密、KRC 歌词解密等）全部内置在 Rust 端的 `source-kugou` crate 中，启动时只会运行 Vite（开发模式）和音频引擎，安装完成后直接打开应用、扫码登录即可使用。

应用数据（登录凭据、曲库索引、播放历史、歌词与音频缓存）存放在系统应用数据目录，不会上传用户数据。

> 注：v1 的 Flutter 版本曾依赖 [KuGouMusicApi](https://github.com/MakcRe/KuGouMusicApi) 作为独立后端，v2 的 Tauri 版本已将其内置，不再需要。

## 构建运行

环境要求：Node.js 18+、pnpm、Rust toolchain（含 Windows 侧 MSVC 构建工具）

```bash
git clone https://github.com/HHH9201/AudiGo.git
cd AudiGo/desktop
pnpm install
pnpm app:dev   # 开发模式（Vite + Rust 增量编译，热更新）
```

打包发布版：

```bash
pnpm app:build            # NSIS 安装包
pnpm app:build:portable   # 免安装便携版
```

纯前端调试（浏览器预览，不启动 Rust 音频引擎，走内置 mock 数据）：

```bash
pnpm dev   # http://localhost:1420
```

## 技术栈

- Tauri 2（Rust 主进程，窗口/托盘/桌面歌词窗口管理）
- Rust 音频引擎：symphonia（解码）、cpal（输出）、WASAPI 独占支持
- `source-kugou` crate：内置酷狗概念版接口（签名、加密、登录、播放地址、歌词、歌单同步）
- Vue 3 + Pinia + Vue Router + Vite

## 参与贡献

开发环境配置、敏感信息规范与发布流程请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

见 [LICENSE](LICENSE)。
