# AGENTS.md — X-MUSIC

适用全仓；更深层 `AGENTS.md` 优先，用户最新明确指令最高。动手前读 `docs/development.md`（架构、工程约束、验证与发布流程），再读 `docs/design/functional-design.md`、`docs/design/internationalization.md`（竞品看 `docs/design/competitive-benchmark.md`）及对应 `design/` 资产和待改源码。产品介绍在 `README.md`，文档索引在 `docs/README.md`。

## 产品底线

- **Windows 优先的现代桌面音乐播放器**，不是演示壳；技术栈固定 **Rust 1.100.1 / edition 2024 + GPUI/gpui_platform 0.3.0**。
- **本地优先**：P0 不依赖网络/账号；在线能力只通过 Provider 边界接入，UI/业务层不得写死平台，界面不得显示 Provider 名称/来源。
- **禁止演示数据与模拟播放兜底**；空库显示真实空态/导入或搜索入口。
- **日期/语言**：首发 `zh-Hans-CN`、`en-US`；`Locale` 管文案，`Region` 管日期/数字/时长，互不耦合。
- **窗口**：默认约 `1120×720`、最小 `960×640`；禁止整页 transform 缩放，按断点真实重排：
  `Compact <1120`（64px 图标侧栏）、`Medium 1120..1360`（196px 侧栏）、`Wide >=1360`（224px 侧栏）；歌词打开时中央区域切换为“歌曲播放界面”（封面、歌曲信息、同步歌词），队列使用右侧抽屉。
- **四主题均为一等公民**：Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono（浅纸白）。颜色/材质/阴影/圆角/强调色只能取自 `Theme` 令牌，禁止硬编码颜色；浅色主题不得复用暗色玻璃/固定黑阴影；切换主题不得重建业务状态、输入、焦点或队列。
- **排版**：正文 ≥12px、功能性辅助文字 ≥11px；时间/计数/tabular 数字稳定；CJK 与拉丁字体角色分离，不给 CJK/按钮加负字距。
- **交互**：默认/hover/focus/pressed/selected/disabled 必须可辨，焦点不能只靠微弱背景；模态、菜单、Tooltip、Toast、空态、错误态在四主题与双语文案下都可读。

## 架构与边界

| 区域 | 约定 |
| --- | --- |
| `x-music-core` | `Track`/`Playlist`/`LocalSource`/`PlaybackSession`/`AppState`、播放/历史/歌单/搜索规则与单测；不放 UI 状态。`persistence.rs` 只做 schema v1 快照/清洗/版本拒绝，不做磁盘 I/O。 |
| `x-music-engine` | 本地扫描/取消/标签/封面/歌词/曲库合并、解码、cpal 输出/crossfade/队列、Provider 协议与社区多源实现；当前支持 16 种音频格式，`tests/multiformat.rs` 含 10 项集成测试。 |
| `x-music-i18n` | 所有用户可见文案、无障碍名称、错误提示、数量/日期/时长格式都必须走 `MessageKey` + `tr`/`trf`；改文案同步中英文并保持英文语法正确。 |
| `x-music-app` | `XMusicApp` + `AppState` 是唯一事实来源，状态/动作集中在 `app.rs`；常用数据路径为 `app.state.library.tracks/playlists/track(id)/local_sources/local_roots`，没有 `app.state.tracks`/`app.track(id)`。 |
| 组件 | `components/*.rs` 统一 `render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>)`；外壳 `titlebar/sidebar/player_dock/lyrics_panel`，页面/弹层其余文件；复用 `components/mod.rs` 共享控件。滚动区域用 `components/scrollbar.rs` 的统一滚动条。 |
| 专用模块 | `responsive.rs` 的度量类型是 **`LayoutMetrics`**，统一经 `XMusicApp::metrics()`；`text_input.rs` 保持 IME/选区/UTF-16 安全；`operations.rs` 管统一右下角延迟操作进度；`storage.rs` 管原子写/坏文件隔离/重试/flush；`updater.rs` 管启动检查、下载校验与 Windows 重启替换；`system.rs` 仅 Windows 托盘/媒体键；`theme.rs` 只有主题令牌。 |
| 资产 | `docs/`、`design/`、`vendor/gpui-macros/`、`vendor/ape-decoder/`、`crates/x-music-app/assets/backgrounds/`、`crates/x-music-app/assets/fonts/` 均属已跟踪资产，不要删除或当临时文件覆盖；背景 WebP 由 `design/tools/export-backgrounds.mjs` 生成（1920×1200，启动前同步预解码）；编辑用 `apply_patch`，保持最小聚焦改动。 |

## GPUI / 实现约束

- 新 API 先查本地 GPUI 源码/文档，不猜方法签名；不要引入第二套路由、组件状态容器或未经说明的依赖。
- 标题栏继续用 `WindowControlArea::{Drag,Min,Max,Close}` + `app_owns_titlebar_drag: true`；不要回退到未验证的 `start_window_move`/`titlebar_double_click`/`zoom_window()`。
- `Div::on_click` 不自动聚焦；保持模态焦点陷阱/归还、IME 组合态守卫、全局 Space 兜底优先级；修改键盘/焦点逻辑前查 GPUI 源码并实测。
- `ScrollHandle::offset().y` 向下滚动为负值；虚拟列表使用 `scroll_top_from_offset()` 换算；滚动条依赖 `max_offset/bounds/offset` 与共享拖动状态，新增滚动区域必须包一层 `relative()` 并接入 `scrollbar::vertical`。
- 持久化保持单向边界并保留坏文件隔离/旧数据保护；当前 schema v1，实现迁移前不得静默覆盖未知版本。
- 单实例边界：发布构建（`debug_assertions = false`）在 `main` 最开始用 `Local\X-MUSIC-SingleInstance` 互斥量阻止多开，并在获得已有实例时恢复/前置 `Zed::Window` `X-MUSIC` 窗口后退出；开发/调试构建（`cargo run`）必须保留多实例能力。

## 验证与交接

- 常用命令：`cargo check --workspace`、`cargo test --workspace --quiet`、`git diff --check`、`cargo run -p x-music-app`；`cargo fmt --all -- --check` 仍因历史源码未格式化失败，只在用户同意后做全仓格式化。
- 当前基线（2026-12-30，`v0.0.4` 已由 GitHub Actions 发布并验证 exe/zip/SHA256SUMS 与正式产品发布说明；工作区应保持干净）：编译/测试通过 **215** 个（app 94、core 49、engine 62、i18n 10），`git diff --check` 通过；残余 dead-code/unused 警告。先修根因、先跑目标 crate 再跑 workspace；不得删功能、跳过测试、吞异常或空实现换绿。
- 音频输出必须经 `x-music-engine/src/playback/output.rs` 的进程级单线程 `x-music-audio-host` 创建/保存/释放 cpal 流，禁止在 `PlaybackEngine` 管理器线程直接枚举/创建默认设备（cpal 0.15 WASAPI 的 COM 枚举器跨线程会崩溃；无音频设备 runner 已实际复现）。播放输出必须保留 20ms 主增益淡入/淡出（起播/恢复/切歌/seek 淡入，暂停/停止先淡出再到静音），不要在回调中硬切 `active`/`paused`。
- UI 改动不能只凭编译宣称完成：需在 Windows 实际启动并检查 960×640 / 1120×720 / ≥1360、四主题、中英文、滚动/焦点/弹窗/歌词/队列/多选/拖放/IME/托盘/媒体键。当前已完成编译/单测/多格式集成/真实 WAV 与 APE 区间引擎/`E:\music` 扫描/四主题背景 1120×720 抓图与 Aurora 960×640、Neon 1360×760 有限冒烟；完整视觉、听音、在线缓存重启、托盘/媒体键、IME 与 CUE 应用内流程仍未人工验收。
- 汇报简洁中文：先说结果，再说验证与风险；不得把局部检查表述为完整验收。子 Agent 局部结果必须由主 Agent 看 diff 并复跑 workspace 后才采信。
- 省 token 模式：先 `rg -n` 定位只读相关行；命令过滤输出（cargo 只看 error/末尾，git 用 `--stat`/`--short`）；临时脚本一次写好再执行；阶段更新 1 行、最终汇报 ≤10 行；避免重复整段读文件与重复跑同一检查。
- Git：除非用户明确要求，不 `commit`/`push`/建分支/开 PR；被要求时先查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、日志或临时文件。重要阶段/修复阻塞/交接时更新 `docs/development.md` 和本文件基线；不要恢复已停止的 Orca worker，多 worker 需明确互斥文件写集。
