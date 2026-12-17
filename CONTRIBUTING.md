# 开发与贡献说明

感谢关注拾音 (AudiGo)！本文档面向开发者和贡献者，介绍本地开发环境配置、敏感信息规范与发布流程。后端部署与基础构建步骤请先阅读 [README](README.md)。

## 开发环境

- Node.js 18+ 与 pnpm（前端构建）
- Rust toolchain（stable，含 `wasm32` 之外的标准组件）
- Windows：Visual Studio 2022（含 C++ 桌面开发工作负载）
- 本地运行 KuGouMusicApi 后端：Node.js 16+

## 本地开发

```bash
cd desktop
pnpm install
pnpm app:dev      # Tauri 开发模式（Vite + Rust 增量编译，热更新）
pnpm dev          # 纯前端浏览器预览（无 Rust 后端，走内置 mock 数据）
```

前端 Vite 端口固定为 `1420`（Tauri devUrl 依赖它，请勿改动 `strictPort`）。

## 敏感信息规范

提交代码前请确保：

1. **不硬编码任何凭证**：token、密码、Cookie、API Key 一律通过运行时配置或环境变量注入。
2. **不提交私有服务器地址**：示例统一使用 `your-server.com` 或 `localhost`。
3. **不提交本机运行产物**：`desktop/dist/`、`desktop/src-tauri/target/` 等已在 [.gitignore](.gitignore) 中忽略。
4. **截图/演示素材脱敏**：不包含真实账号昵称、头像、收藏与播放记录。

### 发布前检查清单

- [ ] `git status` 无意外文件
- [ ] 全局搜索确认无 token / 私有域名残留
- [ ] `pnpm exec vue-tsc --noEmit` 类型检查无错误
- [ ] Rust 侧 `cargo check` 无错误（在 `desktop/src-tauri` 下执行）
- [ ] 新增第三方代码需附带其原始 LICENSE

## 目录结构

```
desktop/
├── src/                    # Vue 3 前端
│   ├── api/                # 后端封装（Tauri invoke / 浏览器 mock 双实现）
│   ├── stores/             # Pinia 状态（播放器、设置、歌词、收藏、下载）
│   ├── views/              # 页面（发现、歌单广场、曲库、播放、设置等）
│   ├── components/         # 通用组件（播放条、歌词滚动、基础组件库）
│   └── styles/             # 设计令牌与全局样式
├── src-tauri/              # Rust 主进程
│   ├── src/                # Tauri 命令、酷狗源、托盘、任务栏歌词嵌入
│   └── crates/
│       ├── core/           # 音频引擎（symphonia 解码、cpal 输出）、设置存储
│       └── source-kugou/   # 酷狗接口客户端（签名、直链、歌词）
└── dist/                   # 前端构建产物（gitignore）
```

## 提交规范

- 使用清晰的 commit message，建议格式：`类型: 简述`（如 `fix: 修复歌词 429 重试`、`feat: 支持任务栏歌词`）
- 一个 commit 聚焦一件事
- 涉及播放核心逻辑（`src-tauri/crates/core/src/audio.rs`）的改动请附上验证说明

## 许可证

提交即表示同意代码以 [MIT License](LICENSE) 发布。
