# X-MUSIC 开发指南

> 面向贡献者与维护者。产品介绍与下载说明见根目录 [`README.md`](../README.md)，设计规范见 [`design/`](./design/)，发布说明见 [`releases/`](./releases/)。

## 1. 技术栈与平台

- 平台目标：Windows 10/11 x64（当前唯一发布目标；macOS/Linux 尚未验证）。
- 语言与 UI：Rust **1.100.1**、edition 2024、GPUI 0.3.0、`gpui_platform` 0.3.0。
- 音频：cpal 0.15 WASAPI 输出，Symphonia 及纯 Rust 解码器。
- 国际化：`x-music-i18n`，首发 `zh-Hans-CN` 与 `en-US`。
- 工具链通过 [`rust-toolchain.toml`](../rust-toolchain.toml) 固定；构建需要 Windows MSVC 工具链与 Windows SDK。

## 2. 仓库结构

```text
x-music/
├─ crates/
│  ├─ x-music-app/        GPUI 桌面应用：窗口、组件、主题、响应式、输入、存储与系统集成
│  ├─ x-music-core/       领域模型、AppState、播放会话规则、持久化 schema v1 快照与清洗
│  ├─ x-music-engine/     本地扫描/元数据、格式解码、cpal 输出、队列、Provider 协议与在线源
│  └─ x-music-i18n/       中英文案、MessageKey、占位符格式化与本地化格式工具
├─ docs/                  文档中心（本指南、设计规范、发布说明）
├─ design/                设计稿、预览图、视觉研究资料与离线资源导出工具
├─ vendor/                随仓库跟踪的 GPUI 宏与 APE 解码器源码
├─ AGENTS.md              仓库级工程规则与约束
└─ README.md              产品介绍与下载入口
```

## 3. 架构概览

### 3.1 Core：状态与规则

- `AppState` 是唯一业务事实来源，包含 `Library`、`PlaybackSession`、路由、历史与设置。
- 常用数据路径：`app.state.library.tracks`、`playlists`、`track(id)`、`local_sources`、`local_roots`；不存在 `app.state.tracks` 或 `app.track(id)`。
- `persistence.rs` 只负责 schema v1 快照、序列化清洗、版本拒绝与恢复，不做磁盘 I/O。
- 删除本地文件、清理在线缓存和删除歌单的曲目/引用清理规则集中在 core 中实现，UI 只触发动作。

### 3.2 Engine：扫描、解码与输出

- `library`：递归扫描、取消/进度、元数据/封面/歌词、CUE 分轨、APE 区间与曲库同步。
- `playback`：
  - 播放管理器线程维护队列、播放状态、交叉淡入淡出与 seek。
  - 解码工作线程负责解码、声道映射、线性重采样与向缓冲队列写入。
  - `output.rs` 通过进程级单线程 `x-music-audio-host` 创建/保存/释放所有 cpal 流，规避 cpal WASAPI 全局 COM 枚举器的跨线程崩溃。
  - 主增益保留 20ms 淡入/淡出：起播、恢复、切歌、seek 淡入；暂停、停止先淡出再中断输出，避免爆音。
- 在线播放：
  - `provider` 定义统一协议；`provider_community` 实现社区多源解析、搜索、歌词与线路回退。
  - 下载可直接写入最终缓存路径（`.downloading` 标记），边下边播通过 `StreamWait` + `GrowingSource` 让解码器在文件增长时等待追加数据。
  - 下载或解码失败、本地文件缺失时由 App 自动跳过下一首，避免卡在错误状态。
- 流式下载与缓存清理只处理 X-MUSIC 自己命名的 `online-<hex>.*` 文件，不触碰用户选择目录中的其他文件。

### 3.3 App：界面与集成

- `XMusicApp` 持有 `AppState`、`Theme`、`Locale`、输入实体、滚动句柄、在线任务与系统托盘集成。
- 组件统一入口：`components/*.rs` 的 `render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>)`。
- 外壳组件：`titlebar`、`sidebar`、`player_dock`、`lyrics_panel`；页面与弹层分别位于 `pages.rs`、`settings.rs`、`discover.rs`、`search_page.rs`、`playlist_page.rs`、`create_playlist.rs`、`overlays.rs` 等。
- 滚动区域使用统一 `components/scrollbar.rs` 滚动条；虚拟列表用 `scroll_top_from_offset()` 换算。
- `responsive.rs` 的 `LayoutMetrics` 统一经 `XMusicApp::metrics()` 获取，按真实断点重排：
  - Compact `<1120`：64px 图标侧栏；
  - Medium `1120..1360`：196px 侧栏；
  - Wide `>=1360`：224px 侧栏；最小窗口 `960×640`，默认 `1120×720`。
  - 歌词打开时中央区域切换为“歌曲播放界面”（左侧封面与歌曲信息，右侧歌词面板），队列保持右侧抽屉；不占用跨页面的固定右栏。
- 主题：`theme.rs` 只定义令牌；四套主题（Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono）共享交互语义，不硬编码颜色或固定黑阴影。
- 持久化与缓存：
  - 默认状态：Windows `%APPDATA%\X-MUSIC\state.json`；macOS `~/Library/Application Support/X-MUSIC/state.json`；Linux `$XDG_DATA_HOME/X-MUSIC/state.json` 或 `~/.local/share/X-MUSIC/state.json`（schema v1）。
  - 封面缓存：`%APPDATA%\X-MUSIC\covers\`。
  - 在线歌曲缓存：默认 `%APPDATA%\X-MUSIC\online\`，可在设置中修改、查看占用空间与清除。
  - 本地歌曲歌词缓存：`%APPDATA%\X-MUSIC\lyrics\`，本地歌词（侧车/内嵌）优先，缺失时按标题/艺人/专辑自动匹配在线歌词并缓存。
  - 自动更新：发布构建启动后后台检查 GitHub Releases 最新版本，下载到 `%LOCALAPPDATA%\X-MUSIC\updater\` 并校验 `SHA256SUMS.txt`；完成后右下角提示重启升级或跳过该版本（跳过版本记录在 updater 目录，暂存文件在重启替换后清理）。
- Windows 集成：发布构建启用 `Local\X-MUSIC-SingleInstance` 单实例互斥量、托盘、媒体键与任务栏缩略图工具栏（上一曲/播放暂停/下一曲/随机，`ITaskbarList3::ThumbBarAddButtons` + 主窗口子类化接收 `WM_COMMAND`）；调试构建保留多实例能力。
- 跨平台基础：
  - 构建脚本仅在 Windows 编译 `.rc/.ico` 图标资源；Linux 启用 `gpui_platform` 的 `x11` + `wayland` feature。
  - 数据目录：Windows `%APPDATA%\X-MUSIC`；macOS `~/Library/Application Support/X-MUSIC`；Linux `$XDG_DATA_HOME/X-MUSIC` 或 `~/.local/share/X-MUSIC`。
  - 非 Windows 初步实现 `xdg-open` / `open` 打开链接与基于 Unix socket 的单实例保护；自动更新目前仅 Windows 启用。
  - 打包资产：`packaging/linux/`（desktop 与 png 图标）、`packaging/macos/Info.plist`；`.github/workflows/cross-platform.yml` 构建 Linux x86_64 tar.gz 与 macOS Universal `.app` zip（macOS 目前为 ad-hoc 签名，尚需 Developer ID + notarization）。
  - 待补齐：macOS 菜单栏/媒体中心/原生菜单与公证、Linux 托盘/MPRIS、Linux/macOS 自动更新、平台音视频与手势实测。

## 4. 本地开发

```powershell
git clone https://github.com/xsi640/x-music.git
cd x-music

cargo check --workspace
cargo test --workspace --quiet
cargo run -p x-music-app
```

常用检查：

- `cargo check --workspace`
- `cargo test --workspace --quiet`
- `git diff --check`
- 目标 crate 优先：修改后先跑目标 crate 测试，再跑 workspace。
- `cargo fmt --all -- --check` 仍因历史未格式化源码失败；未经明确同意不做全仓格式化。
- 当前残余 dead-code/unused 警告属于既有基线，不要用删除功能或空实现换取“零警告”。

当前自动测试基线：`cargo test --workspace --quiet` 219 项通过（app 93、core 52、engine 64、i18n 10）。

## 5. 工程约束

- **禁止演示数据与假播放兜底**：空库显示真实空态或导入/搜索入口；所有播放走真实解码与音频输出。
- **本地优先**：在线能力仅通过 Provider 边界接入，默认关闭，需用户在设置中启用；UI 不显示 Provider 名称/来源作为内容卖点。
- **文案与格式**：所有用户可见文案、无障碍名称、错误提示和数量/日期/时长格式均走 `x-music-i18n` 的 `MessageKey` + `tr`/`trf`；改文案同步中英文并保持英文语法正确。
- **主题令牌**：组件只消费 `Theme` 令牌/helper；四套主题下 hover/focus/pressed/selected/disabled/弹窗/菜单/Tooltip/Toast/空态/错误态都要可读。
- **排版**：正文 ≥12px、功能性辅助文字 ≥11px；时间与计数使用等宽数字；CJK 与拉丁字体角色分离，不给 CJK/按钮加负字距。
- **GPUI**：新 API 先查本地 GPUI 源码；标题栏继续用 `WindowControlArea::{Drag, Min, Max, Close}` + `app_owns_titlebar_drag: true`；`Div::on_click` 不自动聚焦，保持模态焦点陷阱/归还、IME 组合态守卫与全局 Space 优先级。
- **持久化**：保持 schema v1 单向边界、坏文件隔离、旧数据保护；实现迁移前不得静默覆盖未知版本。
- **资产**：`docs/`、`design/`、`vendor/gpui-macros/`、`vendor/ape-decoder/`、背景 WebP、字体与 `crates/x-music-app/assets/` 都是已跟踪资产，不要删除或当临时文件覆盖。
- **UI 验收**：UI 改动不能只凭编译宣称完成，需在 Windows 实际检查 960×640 / 1120×720 / ≥1360、四主题、中英文、滚动/焦点/弹窗/歌词/队列/多选/拖放/IME/托盘/媒体键。

## 6. 发布流程

1. 更新 `Cargo.toml` / `Cargo.lock` 的 workspace 版本。
2. 新增 `docs/releases/$tag.md` 产品发布说明（版本概览、更新内容、兼容性、已知限制）。
3. 提交并推送 `main`，创建并推送 `v*` tag（或手动执行 **Actions → Release → Run workflow** 并填写 tag）。
4. Release workflow 会运行 `cargo test --workspace --quiet`、构建 Windows release 包、生成 zip 与 `SHA256SUMS.txt`，并优先使用 `docs/releases/$tag.md` 作为发布说明正文，再追加下载安装、校验和与构建信息。
5. 核对 Release 附件、说明、SHA-256 与工作流状态。

## 7. 人工验收清单

- 四主题 × 中英文 × 960/1120/1360 实际窗口视觉与文字可读性。
- 本地扫描、多格式音频解码、CUE 分轨、播放/暂停/seek/音量/循环/随机/交叉淡入淡出。
- 在线搜索、边下边播、下载失败/缺失文件自动跳过、缓存目录修改/占用统计/清除。
- 本地文件删除（右键与多选；CUE 镜像分轨仅从媒体库移除并记录 ignored 隐藏状态、不删除文件）、播放列表（队列）单曲移除/清空、歌单删除、弹窗确认焦点归还与键盘操作。
- 歌词同步/翻译、托盘/媒体键、单实例恢复与置前、IME/读屏与焦点环。

## 8. 相关文档

- [文档中心](./README.md)
- [功能设计规范](./design/functional-design.md)
- [多语言与本地化规范](./design/internationalization.md)
- [竞品功能基准](./design/competitive-benchmark.md)
- [仓库工程规则](../AGENTS.md)
