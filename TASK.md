# X-MUSIC 开发交接

> 更新时间：2026-12-18（Asia/Shanghai）
>
> 当前状态：**已暂停功能开发并完成跨机器交接；完整 Rust 工程、文档与本文件已提交并推送到 `origin/main`**。本轮没有修改业务代码，没有启动或继续任何 worker。

## 1. 当前任务目标

打造一个 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈：Rust 1.100.1（edition 2024）+ GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 视觉：参考国际一流播放器与现代设计网站，不做国内模板化风格；提供 **Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono** 四套主题。
- 语言：首发 **简体中文（zh-Hans-CN）+ English（en-US）**，界面语言与地区格式分离，所有用户可见文案走 i18n。
- 核心能力方向：搜索歌曲与歌单、创建和管理歌单、播放队列与播放控制、同步歌词与翻译入口、音乐库/最近/收藏/本地音乐。
- 窗口哲学：默认 **1120×720**、最小 **960×640**；按断点重排而不是整体缩放，保证缩小后核心区域仍可使用。
- 产品阶段：先完成可演示、可验证的本地优先桌面 MVP，再补真实本地音频引擎、持久化与合法 Provider；不在 P0 写死任何在线服务。

当前阶段的直接目标不是继续实现功能，而是让下一台机器上的 Agent 能依据本文件恢复上下文并继续开发。

## 2. Git 快照与跨机器恢复

检查结果：

```text
分支：main，跟踪 origin/main
最近提交：
  b834d88 design: add five music player UI concept studies
  91bb3f0 first commit

已跟踪内容：README.md、design/**（五张设计稿、研究截图、字体与脚本），以及本次交接提交纳入的 .gitignore、Cargo.lock、Cargo.toml、TASK.md、crates/、docs/、rust-toolchain.toml、vendor/
本地忽略：/target/、.serena/、IDE 目录、日志和系统杂项
```

完整工程已通过交接提交推送到 `origin/main`，新机器可以通过克隆仓库恢复源码、设计资料与交接文档。`.serena/` 是本地 Agent 工具配置，不随工程提交；克隆后如需使用 Serena 可在本地重新生成。当前 app crate 仍存在第 7 节所列的未修复编译错误，这次提交是暂停开发的工作快照，不代表已可运行发布。

## 3. 已完成的工作

### 3.1 产品设计与资料

- `docs/functional-design.md`：完成产品愿景、P0/P1/P2 版本边界、信息架构、视觉/交互契约、搜索/歌单/播放/歌词子系统、验收标准等。
- `docs/competitive-benchmark.md`：完成 Spotify、Apple Music、TIDAL、Qobuz、Deezer、YouTube Music 及桌面/本地播放器的功能基准。
- `docs/internationalization.md`：完成简体中文 + English、字体回退、地区格式、IME、排版和验收规范。
- `design/`：已有五张概念稿及响应式研究资产；对应四套主题（Aurora Glass 含播放与搜索两个视图），并保存了国际设计网站与播放器的研究截图。

### 3.2 Rust / GPUI 工程骨架

- Workspace 已拆分：`x-music-app`（GPUI 界面）、`x-music-core`（领域/状态/演示数据）、`x-music-i18n`（双语与格式化）。
- `x-music-app` 已接入 GPUI 0.3.0 与 `gpui_platform`，注册 Sora 可变字体，默认窗口 1120×720、最小 960×640、透明自绘标题栏。
- `responsive.rs` 已建立三档真实重排逻辑：
  - Compact `<1120`：64px 图标侧栏，歌词为 286px overlay 抽屉。
  - Medium `1120..1359`：196px 侧栏，272px inline 歌词栏。
  - Wide `>=1360`：224px 侧栏，306px inline 歌词栏。
- `theme.rs` 已实现四套主题令牌；组件中没有发现硬编码颜色值，浅色主题设计原则为避免黑玻璃和固定黑阴影。
- `text_input.rs` 已有自绘输入组件、选区/剪贴板/IME 基础处理及 `TextInput` key context。
- `app.rs` 已建立 `XMusicApp` 状态容器、路由/前进后退、播放队列、模拟计时播放、收藏、主题/语言/地区、创建歌单、加入歌单、队列抽屉、Toast 等状态与公开操作。

### 3.3 已有界面模块（当前源码中）

- 旗舰页面：Discover 首页（`discover.rs`）、全局搜索（`search_page.rs`）、歌单详情（`playlist_page.rs`）。
- 次级页面：Library / Recent / Favorites / Local / Settings 分发与共享组件（`pages.rs`）。
- 弹层：新建歌单（`create_playlist.rs`）、设置页（`settings.rs`）、播放队列/加入歌单/Toast（`overlays.rs`）。
- 外壳：新版标题栏（`titlebar.rs`）、重建中的侧栏（`sidebar.rs`），以及共享组件与曲目行辅助（`mod.rs`）。
- 封面与图标：`covers.rs`、`icons.rs`；字体资产：`crates/x-music-app/assets/fonts/Sora[wght].ttf` 与 OFL 文本。

### 3.4 核心数据与国际化

- `x-music-core`：演示曲库（10 首演示曲目、6 个演示歌单）、播放状态机、随机/循环、队列、历史栈、中英双语搜索、歌词当前行选择、创建歌单、加入/喜欢等；7 个单元测试通过。
- `x-music-i18n`：`Locale`、`Region`、集中 `MessageKey`、`tr` / `trf`、数字/日期/时长等格式化；6 个单元测试通过。

### 3.5 已实际验证的命令

```powershell
cargo test -p x-music-core -p x-music-i18n --quiet
```

结果：`x-music-core` 7 passed，`x-music-i18n` 6 passed，共 **13 个测试通过**。

```powershell
cargo check --workspace
```

结果：**失败，退出码 101，`x-music-app` 当前有 14 个编译错误、1 个警告**，详见第 7 节。

## 4. 尚未完成的工作

- 修复 `x-music-app` 当前全部编译错误，使整个 workspace 可编译、可测试、可启动。
- 完成并验收重建后的 `sidebar.rs` 与新版 `titlebar.rs`（布局、选中态、tooltip、可访问性、窄窗表现）。
- 升级仍是旧版的 `lyrics_panel.rs` 与 `player_dock.rs`：
  - 歌词面板的完整标签/信息/当前行高亮、点击 seek、滚动跟随策略、翻译切换、Compact 抽屉、来源/音质 footer 等。
  - 播放栏可拖动进度与音量滑块、键盘操作与合适的层级/对比度。
- 全局快捷键、焦点环、模态焦点陷阱、`Esc` 关闭、`Ctrl+Enter` 提交、关闭后焦点回退、IME 组合期间保护。
- 修复 12/24 小时格式语义、播放时长显示、输入观察器实时刷新、新建歌单草稿与 Compact 布局等问题。
- 列表多选、右键菜单、拖放排序、批量操作等高级交互。
- 真实本地库扫描/导入、标签与封面读取、真实音频解码输出、磁盘持久化与恢复、Windows 媒体控制/托盘等系统集成。
- P1 合法在线 Provider（搜索/流媒体/歌词/下载）与能力降级；P0 不写死在线平台。
- 全量 Windows GUI 启动、四主题 × 双语言 × 三断点的截图/视觉回归与高 DPI 验收。
- 在当前工作快照基础上修复编译错误并继续迭代；后续改动继续按功能提交推送（本次交接快照已推送）。

## 5. 修改过的主要文件及目的

| 路径 | 修改/存在目的 | 当前状态 |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `vendor/` | Workspace、固定 Rust 1.100.1 与依赖/平台构建配置 | 未跟踪；仅核心/i18n 逻辑测试已验证 |
| `crates/x-music-app/src/main.rs` | GPUI 启动、注册 Sora 字体、1120×720 窗口、最小尺寸、自绘标题栏选项 | 未通过整包编译验证 |
| `crates/x-music-app/src/app.rs` | 全局状态与动作、路由、播放模拟、主题/语言、弹窗与根布局 | 状态 API 较完整；整包未编译通过 |
| `crates/x-music-app/src/responsive.rs` | 三档断点与侧栏/歌词/间距/字号度量，真实重排 | 含 2 个单测，但 app 无法编译故当前无法运行 |
| `crates/x-music-app/src/theme.rs` | 四套主题令牌、字体角色、表面/强调色/阴影 | 已接入；GUI 未目视验收 |
| `crates/x-music-app/src/text_input.rs` | 自绘文本输入、选区、IME/剪贴板/焦点基础 | 仅作为 app 模块存在，当前整包未通过编译 |
| `crates/x-music-app/src/components/pages.rs` | Library / Recent / Favorites / Local / Settings 分发及共享组件 | 新版本，当前整包未验证 |
| `crates/x-music-app/src/components/discover.rs` | Discover 首页、Now Playing Hero、歌单/最近/收藏区 | 新版本，当前整包未验证 |
| `crates/x-music-app/src/components/search_page.rs` | 搜索查询、分段筛选、空态、歌单/歌曲结果 | 新版本，当前整包未验证 |
| `crates/x-music-app/src/components/playlist_page.rs` | 歌单详情、响应式拼贴 Hero、曲目表 | 新版本，当前整包未验证 |
| `crates/x-music-app/src/components/create_playlist.rs` | 创建歌单弹窗、校验、选歌、顺序、提交 | 新版本，当前整包未验证；有未使用导入 |
| `crates/x-music-app/src/components/settings.rs` | 四主题、语言、地区、时钟、crossfade、reduce motion 等设置 UI | 新版本，当前整包未验证；无磁盘持久化 |
| `crates/x-music-app/src/components/overlays.rs` | 播放队列、加入歌单弹窗、Toast | 新版本，当前整包未验证 |
| `crates/x-music-app/src/components/titlebar.rs` | 新版标题栏，改用 `WindowControlArea` | **2 个编译错误待修**；未运行验收 |
| `crates/x-music-app/src/components/sidebar.rs` | 最近重建的侧栏（导航、歌单、主题切换、底部设置） | **重建未完成，12 个编译错误待修**；视觉未验收 |
| `crates/x-music-app/src/components/player_dock.rs` | 常驻播放栏、进度、音量、队列控制 | **旧版未升级**，存在低字号与不可拖动控件 |
| `crates/x-music-app/src/components/lyrics_panel.rs` | 同步歌词面板/抽屉 | **旧版未升级**，缺多项计划交互 |
| `crates/x-music-app/src/components/mod.rs` | 标题、按钮、曲目行、空态、歌单卡片等共享 UI | 旧版共享辅助，含低于 11px 的字号 |
| `crates/x-music-core/src/lib.rs` | 领域模型、演示数据、播放状态、搜索、歌词、历史、歌单 | 7 个测试通过；无真实音频/存储 |
| `crates/x-music-i18n/src/lib.rs` | 双语消息键、地区格式、数量/时长等格式化 | 6 个测试通过；`format_clock_12h` 语义有误 |
| `docs/*.md` | 功能设计、竞品基准、多语言规范 | 未跟踪；供后续实现依据 |
| `design/**` | 五张视觉概念稿、研究截图、字体与预览资产 | 已跟踪，已在最近提交中 |
| `TASK.md` | 本跨机器交接文档 | 本轮新增；未跟踪 |

## 6. 当前实现思路和重要技术决策

1. **本地优先、演示数据先行**：当前 `AppState::demo()` 提供完整可交互的演示曲库与初始播放队列；界面和领域逻辑先跑通，再替换为真实本地库、音频引擎和 Provider。所有“播放”目前只是 250ms 定时推进位置，不是真实音频。
2. **GPUI 0.3 原生状态模型**：`XMusicApp` 持有 `AppState`、主题、语言、输入实体、滚动句柄和计时任务；子组件接受统一 `render(app, window, cx)` 入口。主题/语言变化时通过 `sync_text_inputs` 更新样式和占位符，不重建实体，避免丢失焦点/输入状态。
3. **Windows 自绘标题栏安全路径**：当前标题栏使用 GPUI 的 `WindowControlArea::{Drag, Min, Max, Close}`。已核对 GPUI 0.3 / Windows 后端：`start_window_move` 与 `titlebar_double_click` 在 Windows 未实现；`zoom_window()` 未确认可可靠切换最大化/还原。不要改回这些 API，除非已在当前 Windows 平台上重新验证。
4. **重排而非缩放**：断点只改变侧栏宽度、歌词呈现法、间距、Hero 尺寸等；不把整张界面做 transform 缩放。Compact 下侧栏变图标栏、歌词变 overlay 抽屉，仍是可操作的完整布局。
5. **主题令牌而非组件内散落颜色**：组件通过 `Theme` 取色与字体角色；浅色 Editorial Mono 需保持浅色表面语义，不能复用暗色玻璃或固定黑阴影。
6. **i18n 为架构约束**：所有可见 UI 文案用 `tr` / `trf` 与 `MessageKey`，界面语言、地区格式独立；组件源码中未发现硬编码 CJK 文案，静态检索未发现 `TODO` / `FIXME` / `todo!` / `unimplemented!`。
7. **输入法与焦点**：文本输入使用 `TextInput` + `Entity` 观察者模式；后续补模态焦点管理时不要破坏 `marked_range` / IME 组合状态。
8. **协作方式**：用户偏好由主 Agent 与其对话、把任务派给其他 worker 并汇报。此前 Orca worker 均已停止；其中部分 worker 在报告“局部文件可编译”后主工作区仍有其它阻塞错误，恢复后必须以整个 workspace 的 `cargo check` / 测试 / 实际运行结果为准，不能只信单模块汇报。

## 7. 已知问题、错误和风险

### 7.1 当前阻塞编译的 14 个错误

`cargo check --workspace` 当前失败点：

**`crates/x-music-app/src/components/titlebar.rs`**

- 第 96、106 行：`tr(locale, MessageKey::TitleBack / TitleForward)` 返回 `&str`，`title_button` 闭包参数要求 `String`。加 `.to_string()`，或改为接受 `impl Into<SharedString>` / `&str`。

**`crates/x-music-app/src/components/sidebar.rs`（重建未完成）**

- 第 678 行：不存在 `crate::responsive::ResponsiveMetrics`，实际类型名是 `LayoutMetrics`；并且文件末尾重复定义 `impl XMusicApp { fn metrics... }`，与 `app.rs:221` 冲突。正确做法是删除该整段重复 `impl`，让侧栏使用已有的 `app.metrics()`。
- 第 16 行：重复 `metrics` 消除后恢复调用无歧义。
- 第 23 行：`theme.active_row_bg` 是方法，应写 `theme.active_row_bg()`。
- 第 154 行：`MessageKey::SidebarNewPlaylist` 不存在，应核对并使用现有的 `SidebarCreatePlaylist` / `SidebarCreatePlaylistHint` 等活动键。
- 第 170、204 行：`app.state.playlists` 应为 `app.state.library.playlists`。
- 第 229 行：`app.track(id)` 应改为 `app.state.library.track(id)`。
- 第 365 行：`playlist_children` 被声明为 `Vec<Div>` 却推入 `Stateful<Div>`（带 `.id()` 的节点）；调整容器类型/构造方式。
- 第 429、432 行：`app.state.tracks` 应为 `app.state.library.tracks`。

**警告**

- `crates/x-music-app/src/components/create_playlist.rs:4`：未使用导入 `format_track_count`，删除或实际使用。

### 7.2 功能与国际化风险

- **12 小时制实现错误**：`crates/x-music-i18n/src/lib.rs:531` 的 `format_clock_12h` 与 24 小时制基本相同，没有 `hours % 12`、`12` 点归位和 AM/PM。设置页预览与真实时钟语义都不正确。
- **曲目时长不应受 12/24 小时制影响**：`app.rs::format_time()` 在 `use_24_hour_clock == false` 时调用 `format_clock_12h`，导致曲目/播放进度时间格式随时钟设置变化。应把“媒体时长格式化（`m:ss`/`h:mm:ss`）”和“墙上时钟格式化（12/24 小时）”拆开。
- **新建歌单实时刷新不完整**：`app.rs` 中 `create_name_subscription` / `create_desc_subscription` 仅在清除错误时调用 `cx.notify()`；名称/描述变化时字符计数器、草稿摘要等父级 UI 可能不刷新。需要保证每次有效变化都通知，且保留 IME 安全。
- **新建歌单草稿会被清空**：`open_create_playlist()` 每次打开都会清空名称、描述、筛选、已选曲目；与“草稿可恢复/不丢草稿”的设计目标不一致，需明确行为后修正。
- **Overlays 细节**：队列/选歌空态复用了 `MessageKey::SearchNoResultsTitle`，语义不够准确；“加入歌单”弹窗没有“新建歌单并回填”闭环。
- **持久化缺失**：设置、歌单、收藏等只存在内存中的 `AppState`，重启会回到演示数据；设置页所谓持久化并未写磁盘。Crossfade 与 reduce-motion 目前是诚实标注的 Coming Soon，并非真实功能。
- **播放器是演示模拟**：没有音频解码、音频输出、真实 seek/暂停声音、本地文件导入、在线搜索/流媒体或歌词文件解析。

### 7.3 交互与视觉细节债务

- 组件中仍有低于 11px 的功能文字（应统一提高到至少 11px，除非用户明确同意例外）：
  - `sidebar.rs`: 328、419、495（8.5px）、586、618（9.8px）
  - `player_dock.rs`: 202、250、270、309
  - `lyrics_panel.rs`: 49、124
  - `mod.rs`: 295、429、435、445
- `lyrics_panel.rs` 仍是旧版：缺少完整的当前行高亮、点击歌词 seek、手动滚动停止跟随/恢复、翻译呈现、自动滚动、Compact 抽屉细节、来源/音质 footer 与“歌词/信息/相似歌曲”完整体验。
- `player_dock.rs` 仍是旧版：进度是 24 段点击式 segment，不是平滑可拖动滑块；音量是按钮加减；没有滑块键盘方向键/PageUp/Home/End 行为。
- 除 `TextInput` 内部外，未发现全局键盘事件处理器：`Ctrl+K`、`Ctrl+N`、`Ctrl+,`、`Alt+Left/Right`、空格、`Ctrl+←/→`、`M` 静音等快捷键基线未实现。
- 模态焦点陷阱、`Esc` 关闭、`Ctrl+Enter` 提交、关闭后焦点回退、IME 组合状态保护尚未系统实现。
- 列表多选、右键菜单、拖放排序、虚拟列表等尚未实现。
- 新建歌单在 Compact 下可能仍是双栏，需要按规格检查并改为可纵向滚动的单列。

### 7.4 验证与工程风险

- **`x-music-app` 这一版源码尚未成功编译**；此前任何 worker 对单文件的编译通过都不等于整包已验证。核心/国际化的 13 个单测通过，但 `responsive.rs` 的 2 个单测因 app 无法编译而尚未在当前快照运行。
- **从未在 Windows 上实际启动过 GUI 验收**：没有运行截图、字体渲染、主题切换、滚动、拖动、窗口按钮或高 DPI 的可视证据。
- 完整 Rust 工程未入库，跨机器可能丢失实现；这是当前最高工程风险。
- 终端运行 PowerShell 时可能输出 `[ERROR] - (starship::print): Under a 'dumb' terminal`，属于环境提示，不是 Cargo/Rust 错误，可忽略。

## 8. 下一步（按优先级）

1. **在新机器恢复工程**：从 `origin/main` 获取包含 Rust 工程与 `docs/` 的交接提交，确认 `git status` 干净、`TASK.md` 与本文件内容一致，再开始修改。
2. **恢复可编译基线**：按 7.1 修复 `titlebar.rs`、`sidebar.rs`、未使用导入；删除侧栏末尾重复 `impl XMusicApp`。然后依次运行 `cargo fmt --all`、`cargo check --workspace`、`cargo test --workspace`，直到 0 error。
3. **修正高优先语义问题**：拆分媒体时长与 12/24 小时时钟 API；修复创建歌单实时通知/草稿策略；将低于 11px 字号统一提升；核对 Compact 新建歌单布局。
4. **验收外壳与页面**：完成 `sidebar.rs` 重建和 `titlebar.rs` 细节，检查四主题、双语、三断点下的信息密度、选中态、对比度和溢出。
5. **完成歌词与播放栏**：按 `docs/functional-design.md` 和视觉规格升级 `lyrics_panel.rs`、`player_dock.rs`，补可拖动滑块与键盘操作；最后做真实窗口截图验证。
6. **补交互基线**：全局快捷键、焦点环/焦点陷阱、`Esc`、`Ctrl+Enter`、IME 保护、焦点回退、列表键盘导航。
7. **补真实 P0 能力**：本地文件扫描与元数据/封面、音频解码输出、真实队列/seek/音量、磁盘配置与恢复、缺失文件/错误态；再进入 P1 合法 Provider。
8. **再决定提交与发布**：在用户明确要求时 commit / push；不要把设计稿的存在误认为 Rust 工程已推送。

## 9. 继续工作时需要注意的上下文

- 用户标准很高：要国际一流的现代视觉、字体与细节；避免模板感；四套主题都必须“足够好看”，不能只做暗色主题。
- 用户要求默认窗口不要过大，且缩小时必须真实重排保持可用；当前约定是默认 `1120×720`、最小 `960×640`。
- 用户希望主 Agent 负责与用户对话、分派 worker 并汇总；但**当前已暂停，不要自动恢复 worker 或继续开发**，等用户明确说继续。若恢复 Orca 编排，建议重新启动任务并只采信整个 workspace 的最终验证结果。
- 当前机器为 Windows + PowerShell；Rust toolchain 固定 `1.100.1`，已安装 `rustfmt` / `clippy`。
- GPUI 0.3 平台限制结论已写入第 6 节；此前临时研究文件仅存在于原机器临时目录，换机器后应以本文件和本地依赖源码为准。
- 修改业务代码前先检查 `git status`：交接提交后工作区应干净，`.serena/` 由 `.gitignore` 忽略，不应误提交本地 Agent 配置或 `target/`。
- 组件配色走 `Theme` 令牌，文案走 `x-music-i18n`；不要在组件中硬编码十六进制颜色或中英文可见字符串。
- 常用验证命令：

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo test -p x-music-core -p x-music-i18n --quiet
cargo test --workspace
cargo run -p x-music-app
```

## 10. 未验证代码清单

以下内容均属于**源码已写、但当前快照尚未被成功编译/运行验证**：

- 整个 `crates/x-music-app` bin crate（包括 `app.rs`、`main.rs`、`responsive.rs`、`theme.rs`、`text_input.rs` 与全部 `components/*`）：当前 `cargo check --workspace` 失败。
- `sidebar.rs` 最新重建内容：未编译通过，交互与视觉均未验收。
- `titlebar.rs` 新版标题栏：未编译通过；Windows 实际按钮行为和拖拽区域未启动验证。
- `discover.rs`、`search_page.rs`、`playlist_page.rs`、`pages.rs`、`create_playlist.rs`、`settings.rs`、`overlays.rs`：虽然已有实现，但整包未通过编译，主题/语言/弹窗/尺寸切换均没有运行时验收。
- `lyrics_panel.rs`、`player_dock.rs`：文件仍是旧版，且其所在的 app crate 当前无法编译。
- `responsive.rs` 的 2 个单元测试：未在当前快照运行（被 app crate 编译错误阻塞）。
- Sora 字体加载、CJK 字体回退、四主题视觉、滚动/键盘焦点/IME/Toast 动效、960×640 最小窗口、高 DPI：均未做实际 GUI 截图或人工验收。

以下内容已验证：

- `x-music-core` 7 个单元测试、`x-music-i18n` 6 个单元测试全部通过（针对库逻辑，不代表 UI 或性能已验收）。
