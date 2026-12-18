# AGENTS.md — X-MUSIC Agent 工作指南

本文件适用于整个仓库。开始修改前先读完本文件，再按“阅读顺序”核对项目当前状态；若本文件与更具体目录下的未来 `AGENTS.md` 冲突，以更深层文件为准。涉及产品取舍时，以用户最新明确指令为最高优先级。

## 1. 项目使命与产品底线

X-MUSIC 的目标是做一个 **Windows 优先、世界级视觉与体验的现代桌面音乐播放器**。不是演示壳子、不是国内模板感的音乐站仿制、不是“能编译就算完成”的作业。

- 技术栈固定为 **Rust 1.100.1 / edition 2024 + GPUI 0.3.0 + gpui_platform 0.3.0**。
- 用户明确要求：炫酷、现代、好看、细节到位，字体、间距、层级、对比度、状态反馈都要有设计判断；视觉参考国际顶级设计网站与主流现代音乐播放器。
- 核心产品方向：搜索歌曲与歌单、自定义创建和管理歌单、播放控制与队列、同步歌词（逐行、点击 seek、翻译入口）、音乐库/最近/收藏/本地音乐。
- 首发语言固定为 **简体中文 `zh-Hans-CN` + English `en-US`**；界面语言与地区格式相互独立。
- 默认窗口约 **1120×720**，最小 **960×640**；用户嫌默认太大，禁止用整体缩放糊弄小窗，必须按断点真实重排。
- 四套主题都是第一等公民：**Aurora Glass（暗）、Neon Pulse（暗）、Vinyl Atelier（暗暖）、Editorial Mono（浅纸白）**。浅色主题不能直接复用暗色玻璃、白色 hover 或固定黑阴影。
- 本地优先：P0 的核心闭环不依赖网络或账号；在线能力以后通过合法 Provider 接入，不在 UI 或业务层写死某家平台。

## 2. 开始前必读与当前交接基线

阅读顺序：

1. 本文件。
2. `TASK.md`：最新交接、真实编译状态、已知错误、下一步优先级、未验证清单。**它的“暂停时快照”信息可能比本文件更新。**
3. `docs/functional-design.md`、`docs/internationalization.md`；涉及竞品范围时看 `docs/competitive-benchmark.md`。
4. 对应视觉稿：`design/index.html` 的 `#aurora-now`、`#aurora-search`、`#neon-playlist`、`#vinyl-library`、`#editorial-create`，以及 `design/previews/`、`design/research/players/`。
5. 再读要改的源码与调用方。

**交接基线（2026-12-18，HEAD `dfe5bd0` + 本轮未提交改动）：**

- `x-music-app` 的 14 个编译错误与 1 个警告已全部修复；`cargo check --workspace`、`cargo test --workspace`（17 个测试）通过，Windows 上 `cargo run -p x-music-app` 实际启动无 panic。残余警告为 dead-code/noop，不影响构建。
- 本轮已补：真实 12/24 小时与媒体时长拆分、歌单草稿保留与实时通知、全项目 ≥11px 功能文字、Compact 创建歌单单列、歌词点击 seek/跟随滚动/音质 footer、平滑可拖动进度条、全局快捷键与 IME 保护。细节见 `TASK.md` 第 7 节。
- 当前仍是 **演示数据 UI**：`AppState::demo()` 提供 10 首演示曲目、6 个演示歌单；播放是 250ms 定时推进的模拟状态。**没有真实音频解码/输出、本地文件扫描、磁盘持久化、在线搜索或流媒体。**
- GUI 已能启动，但**没有截图级视觉验收**：四主题 × 双语 × 三断点、字体回退、高 DPI、拖动/滚动/快捷键实际行为均未人工确认。
- 用户已明确要求继续完成 `TASK.md` 未竟任务；改动尚未提交，除非用户明确要求，不要 commit/push。
- 不要用删功能、注释测试或把错误藏进空实现来“变绿”。

## 3. 用户协作方式

- 用户希望主 Agent 与其直接对话，负责拆解、分派、验收和汇报；在有子 Agent/Orca 编排能力时，优先把边界清晰、可并行的实现任务交给 worker，自己负责架构、集成与最终验证。
- 汇报用简洁中文，先说结果，再说验证与风险；不要谎称做过没做的验证，尤其不要把“局部文件 cargo check 通过”说成整个应用可用或视觉已验收。
- 不要重复询问已明确的产品决策；有歧义且会影响大量实现时再问。用户要求高，应主动把未验证、已知缺陷如实说明。
- 子 Agent 的局部汇报必须由主 Agent 看 diff 并在整个 workspace 上复跑验证后采信。曾出现 worker 报告完成但共享文件仍无法编译的情况。
- 不修改用户未要求修改的无关内容；不执行破坏性 git 操作。**除非用户明确要求，不要 commit、push、建分支或开 PR；提交前必须确认暂存内容，别把 `.serena/`、`target/` 或临时文件带进去。**

## 4. 仓库地图与职责边界

| 路径 | 职责与注意点 |
| --- | --- |
| `crates/x-music-core/src/lib.rs` | 领域模型（`Track`、`LyricLine`、`Playlist`、`PlaybackSession`、`AppState` 等）、演示数据、状态变换、搜索/播放/历史逻辑与单测。UI 状态不要塞进这里。 |
| `crates/x-music-i18n/src/lib.rs` | `Locale::{ZhHansCn, EnUs}`、`Region::{ZhCn, EnUs, EnGb}`、`MessageKey`、`tr`/`trf`、数量/日期/时长格式化；crate 顶部 `#![forbid(unsafe_code)]`。 |
| `crates/x-music-app/src/main.rs` | GPUI 启动、注册打包的 Sora 字体、窗口选项。透明自绘标题栏、`app_owns_titlebar_drag: true`。 |
| `crates/x-music-app/src/app.rs` | `XMusicApp` 状态与动作入口（路由、播放、收藏、主题/语言/地区、弹窗、Toast、根布局、250ms 计时）。组件通过它读写状态，不要另起平行状态源。 |
| `crates/x-music-app/src/theme.rs` | 四套主题颜色/材质/阴影/字体角色令牌；组件只消费令牌。 |
| `crates/x-music-app/src/responsive.rs` | `Breakpoint`、`LayoutMetrics`、`layout_for_width(width)`；实际度量类型名是 **`LayoutMetrics`**，不要在组件另造 `ResponsiveMetrics` 或重复为 `XMusicApp` 写 `metrics()`。 |
| `crates/x-music-app/src/text_input.rs` | 自绘 `TextInput` 实体、选区、剪贴板、IME/焦点基础。修改时优先保持 IME 与选区安全。 |
| `crates/x-music-app/src/covers.rs`、`icons.rs` | 主题化封面与图标路径/绘制辅助；不要引入风格混杂的图标。 |
| `crates/x-music-app/src/components/*.rs` | 页面/外壳/弹层 UI，统一 `render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>)` 形态。`titlebar`、`sidebar`、`player_dock`、`lyrics_panel` 是常驻外壳；`discover`、`search_page`、`playlist_page`、`pages`、`settings`、`create_playlist`、`overlays` 为页面/弹层。 |
| `docs/`、`design/` | 产品规范、i18n 规范、竞品基准和视觉稿；已跟踪，属于产品资产，不要当临时文件删除或随意覆盖。 |
| `TASK.md` | 暂停/交接文档；记录当前真实状态、未完成项与风险。恢复开发或新交接时更新它。 |
| `vendor/gpui-macros/` | 随仓库跟踪的 GPUI 宏源码副本；不要无理由修改。 |

## 5. 视觉、主题与响应式规则

- 先读 `docs/functional-design.md` 的视觉/交互契约与对应 `design/` 概念稿，再改样式；不要凭印象发明另一套设计语言。
- 通过 `XMusicApp::metrics()` / `LayoutMetrics` 按窗口宽度重排，**禁止对整页做 transform 缩放**：
  - `Compact`（`< 1120`）：64px 图标侧栏，不显示侧栏文字标签，歌词以 286px overlay 抽屉呈现。
  - `Medium`（`1120..1360`）：196px 侧栏，272px inline 歌词栏。
  - `Wide`（`>= 1360`）：224px 侧栏，306px inline 歌词栏。
- 所有颜色、边框、背景材质、圆角、阴影、强调色必须取自 `Theme` 令牌（如 `theme.bg`、`theme.panel`、`theme.text_muted`、`theme.accent`、`theme.shadow_color`）。组件内禁止散落十六进制颜色或绕过主题的固定黑白值。
- 四套主题共享同一交互语义，但视觉语义各自成立：`Editorial Mono` 是浅纸白主题，必须使用浅色表面、边框、hover 与阴影策略，不能照搬暗色玻璃或固定黑阴影。主题切换即时生效，且不得重建业务状态、丢失输入/焦点/队列。
- 排版底线：核心正文不小于 12px，功能性辅助文字不小于 11px；小于 11px 只允许装饰性编号或键帽，且不能承载唯一信息。时间、时长、计数、进度等使用等宽/tabular 数字，避免数字变化时抖动。
- 拉丁与 CJK 使用各自正确的字体角色/行高；不要给 CJK 或按钮加负字距，不要用简体中文字体替代其他文字系统。Sora 由 `main.rs` 打包注册；完整字体回退、断行与混排规则见 `docs/internationalization.md`。当前 CJK 打包字体/回退尚未经过真实验收，不能当作已完成。
- 每个可交互元素必须有可辨认的默认、hover、focus、pressed/selected、disabled 状态；焦点不能只靠轻微背景变亮表达。模态、菜单、Tooltip、Toast、空态、错误态都要在四主题和两种语言下可读。
- 文案必须为英文扩展和长译文留空间：检查换行、截断、溢出与 Tooltip，不能假设文案永远等于中文长度。主要按钮/表格/标题在 960×640 与 1120×720 下必须仍可操作。
- 修改 UI 时尽量复用 `components/mod.rs` 的共享辅助（`icon_button`、`pill_button`、`action_button`、`page_header`、`section_title`、`track_row`、`empty_state`、`playlist_card`），保持圆角、内边距、图标尺寸与状态反馈一致。

## 6. GPUI / Rust 技术约束

- 组件统一入口：`pub fn render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>) -> impl IntoElement`。不要自行引入第二套组件状态容器或平行路由。
- 单一事实来源是 `XMusicApp` + `AppState`（`app.state.library` 等）。常用数据路径是 `app.state.library.tracks`、`app.state.library.playlists`、`app.state.library.track(id)`；不要写已不存在的 `app.state.tracks` / `app.state.playlists` / `app.track(id)`。
- `responsive.rs` 的类型是 `LayoutMetrics`（不是 `ResponsiveMetrics`）；度量统一通过 `XMusicApp::metrics()` 获取，不要重复实现 `impl XMusicApp` 的 `metrics()`。
- 状态与动作（路由、播放、收藏、主题、语言、地区、弹窗、Toast、搜索过滤等）放在 `app.rs` 的公开方法中，由组件调用 `cx.listener` 等转发；业务规则优先落在 `x-music-core`。
- `tr(locale, key)` 返回 `&'static str`；参数要求 `String` 时显式 `.to_string()`，或把辅助函数签名改为接受 `impl Into<SharedString>` / `&str`。带 `{name}` 占位符的文案使用 `trf`。
- Windows 标题栏继续使用 GPUI 的 `WindowControlArea::{Drag, Min, Max, Close}` 与 `app_owns_titlebar_drag: true`。已核对的 GPUI 0.3 Windows 后端限制：`start_window_move`、`titlebar_double_click` 未实现，`zoom_window()` 未确认能可靠切换最大化/还原；不要回退到这些 API，除非在当前 Windows 版本上重新验证并记录结论。
- `text_input.rs` 的输入法和选区逻辑是高风险区：保持 `marked_range` / IME 组合态保护；组合输入期间不触发提交、搜索、播放或抢用 `Enter`/`Esc`/方向键。主题/语言变化优先通过 `sync_text_inputs` 原地更新样式与占位符，不重建 `Entity<TextInput>`。
- GPUI 相关疑问先查 vendored/本地依赖源码和官方文档，再写 API；不要凭旧版 GPUI 记忆猜测方法签名。
- 注意区分“设计契约”与“当前已实现”：`docs/functional-design.md` 约定的全局快捷键、模态焦点陷阱、`Esc`/`Ctrl+Enter`、滑块键盘操作、多选/右键/拖放/虚拟列表等，当前源码大多**尚未实现**；修改前先在源码确认。

## 7. 国际化与排版规则

- 所有用户可见文案必须走 `x-music-i18n` 的 `MessageKey` + `tr` / `trf`；组件内禁止硬编码中英文可见字符串、错误提示或无障碍名称。
- 首发仅维护 `zh-Hans-CN` 与 `en-US`。修改任一文案时同步更新两份字典，并检查对应布局在两种语言下不溢出、不截断关键含义。
- 界面语言（`Locale`）控制文案与字体回退；地区格式（`Region`）控制日期、时间、数字、计数等格式，两者不得耦合。
- 已知 i18n 缺陷（当前**不是正确实现**）：`format_clock_12h` 尚未真正处理 12 小时制/AM-PM；`app.rs::format_time()` 把媒体时长与墙上时钟格式混用。修复时拆开“媒体时长 `m:ss`/`h:mm:ss`”与“12/24 小时时钟”两个概念，并补测试。
- 新增格式逻辑时优先放在 `x-music-i18n` 并补单元测试；不要只改界面显示层。
- 用户可见文案若涉及长字符串或复数/计数，按现有 `trf`/数量格式化模式扩展，保持英文语法正确。

## 8. 修改与工程纪律

- 编辑文件使用 `apply_patch`；不要用其他打补丁方式或脚本批量重写业务代码。保持现有代码风格，改动最小且聚焦任务。
- 不修无关 bug，不做未被要求的大重构；若发现阻塞或风险，在最终汇报和 `TASK.md` 中说明。
- 当前 `x-music-app` 尚不能整包编译。恢复开发时先修复已知阻塞，再添加功能；不允许通过删除功能、注释/跳过测试、吞异常或空实现让检查“变绿”。
- 不引入未经说明的新依赖；技术栈固定 Rust + GPUI，样式与图标遵循仓库已有资产，不引入风格混杂的第三方 UI 套件。
- 完成重要阶段、修复阻塞或改变交接状态后，更新 `TASK.md`，并同步修正本文件第 2 节与验证基线；不要把未验证代码标成已完成。
- 遵循 `.gitignore`：不要提交 `target/`、`.serena/`、IDE 配置、日志、临时研究文件或本机路径。注意 `vendor/gpui-macros/`、`design/`、`docs/` 属于已跟踪资产。
- 除非用户明确要求，不执行 `git commit`、`git push`、建分支或开 PR；被要求提交时，先检查 `git status` 与 staged diff，只提交相关变更。

## 9. 验证与验收

常用命令（PowerShell，在仓库根目录）：

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo test -p x-music-core -p x-music-i18n --quiet
cargo test --workspace
cargo run -p x-music-app
```

- 验证顺序：先针对改动 crate/单测，再整个 workspace；任何 worker 的局部检查结果都要由主 Agent 检查 diff 并复跑全量 `cargo check --workspace` 后采信。
- 当前基线：`cargo check --workspace`、`cargo test --workspace` 全绿；测试为 `x-music-core` 7 个、`x-music-i18n` 8 个、`x-music-app` 2 个。`cargo fmt --all -- --check` 仍失败（基线源码未格式化，本轮未做全仓重排）。
- UI 改动不能只凭“能编译”宣称完成：必须在 Windows 上实际启动 `cargo run -p x-music-app`，至少人工检查 960×640、1120×720、>=1360 宽度，四套主题，简体中文/English，以及滚动、hover、focus、弹窗、歌词和播放条状态。当前 GUI 已启动但从未完成截图级视觉验收。
- 不要编造验证结果；若因编译阻塞或环境限制没运行某项验证，明确写出“未验证”。

## 10. Git 与交接工作流

- 当前分支 `main`，跟踪 `origin/main`。最近提交：`89e774c chore: checkpoint Rust GPUI skeleton and handoff`、`b834d88 design: add five music player UI concept studies`、`91bb3f0 first commit`。
- `TASK.md` 是权威交接文档；恢复或暂停工作时先核对它与实际 `git status` / `git diff` / 编译结果是否一致。
- 恢复开发建议顺序（以 `TASK.md` 的优先级为准）：修复 `x-music-app` 编译阻塞 → 在 Windows 实际启动并截图验收现有页面 → 完成 `lyrics_panel.rs` 与 `player_dock.rs` → 修 i18n/交互债务 → 真实音频、本地库与持久化 → 在线 Provider。
- 暂停交接时不要改业务代码；更新 `TASK.md` 记录目标、已完成/未完成、主要文件、技术决策、已知问题、验证状态、下一步与未验证清单，最后检查 `git status` / `git diff`。
- 多 Agent 协作时明确文件写集，避免多个 worker 同时改共享文件（`app.rs`、`components/mod.rs`、`pages.rs` 等）；主 Agent 负责集成与最终验证。此前 Orca worker 均已停止，不要自动恢复，除非用户明确要求。
