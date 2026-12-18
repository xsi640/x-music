# X-MUSIC 开发交接

> 更新时间：2026-12-18（Asia/Shanghai）
>
> 当前状态：**编译阻塞已修复，`cargo check --workspace` 与 `cargo test --workspace` 全绿（17 个测试），GUI 已在本机实际启动且没有启动崩溃**。本轮继续了 §8 的 2–6 项：时钟/媒体时长语义、歌单草稿、字号、Compact 弹窗布局、歌词面板、播放栏拖动、全局快捷键与 IME 保护。改动尚未提交；截图级视觉回归、真实音频与持久化仍未完成。

## 1. 当前任务目标

打造一个 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈：Rust 1.100.1（edition 2024）+ GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 视觉：参考国际一流播放器与现代设计网站，不做国内模板化风格；提供 **Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono** 四套主题。
- 语言：首发 **简体中文（zh-Hans-CN）+ English（en-US）**，界面语言与地区格式分离，所有用户可见文案走 i18n。
- 核心能力方向：搜索歌曲与歌单、创建和管理歌单、播放队列与播放控制、同步歌词与翻译入口、音乐库/最近/收藏/本地音乐。
- 窗口哲学：默认 **1120×720**、最小 **960×640**；按断点重排而不是整体缩放，保证缩小后核心区域仍可使用。
- 产品阶段：先完成可演示、可验证的本地优先桌面 MVP，再补真实本地音频引擎、持久化与合法 Provider；不在 P0 写死任何在线服务。

当前阶段的直接目标是：在可编译基线之上补齐可演示 MVP 的交互与语义细节，并如实记录尚未完成的真实音频/持久化/在线能力。

## 2. Git 快照与跨机器恢复

检查结果：

```text
分支：main，跟踪 origin/main
最近提交：
  dfe5bd0 docs: expand README and add agent guide
  89e774c chore: checkpoint Rust GPUI skeleton and handoff
  b834d88 design: add five music player UI concept studies
  91bb3f0 first commit

已跟踪内容：README.md、design/**（五张设计稿、研究截图、字体与脚本），以及本次交接提交纳入的 .gitignore、Cargo.lock、Cargo.toml、TASK.md、crates/、docs/、rust-toolchain.toml、vendor/
本地忽略：/target/、.serena/、IDE 目录、日志和系统杂项
```

完整工程已通过交接提交推送到 `origin/main`，新机器可以通过克隆仓库恢复源码、设计资料与交接文档。当前工作区有本轮未提交改动（11 个源码文件 + 本文件），`git status` 会显示修改；用户未要求提交，因此没有 commit/push。app crate 已修复全部编译错误并可启动，但仍是演示数据与模拟播放，不是可发布版本。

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

结果：`x-music-core` 7 passed，`x-music-i18n` 8 passed，`x-music-app` 2 passed，共 **17 个测试通过**。

```powershell
cargo check --workspace
cargo test --workspace
```

结果：**均通过**。`x-music-app` 仍有约 19 个 dead-code/noop 警告，不影响构建。

```powershell
cargo run -p x-music-app
```

结果：本机 Windows 实际启动成功，进程持续运行直到被外部终止，没有启动期 panic；**尚未做截图级视觉回归**（截屏工具被环境安全策略拦截）。

## 4. 尚未完成的工作

- 四主题 × 双语言 × 三断点的截图/视觉回归、高 DPI 与字体回退验收（当前仅确认能启动）。
- 模态焦点陷阱与关闭后焦点回退；焦点环的完整键盘导航（已补全局快捷键与 Esc/Ctrl+Enter，但未做焦点陷阱的结构化实现）。
- 音量滑块改为可拖动（当前仍是加减按钮 + 数字；进度条已改为可点击/拖动的平滑滑块）。
- 列表多选、右键菜单、拖放排序、批量操作与虚拟列表。
- 真实本地库扫描/导入、标签与封面读取、真实音频解码输出、真实 seek/暂停、磁盘持久化与恢复、Windows 媒体控制/托盘等系统集成。
- P1 合法在线 Provider（搜索/流媒体/歌词/下载）与能力降级；P0 不写死在线平台。
- `cargo fmt --all -- --check` 仍不通过（基线源码本来就不是 rustfmt 格式；本轮刻意不大批量重排无关文件）。
- 在用户明确要求时再 commit / push。

## 5. 修改过的主要文件及目的

| 路径 | 修改/存在目的 | 当前状态 |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `vendor/` | Workspace、固定 Rust 1.100.1 与依赖/平台构建配置 | 可编译；vendor 未改动 |
| `crates/x-music-app/src/main.rs` | GPUI 启动、Sora 字体、窗口选项、全局/文本输入快捷键绑定 | 本轮新增 keybindings；整包编译通过并已启动 |
| `crates/x-music-app/src/app.rs` | 全局状态与动作、路由、播放模拟、主题/语言、弹窗、快捷键与根布局 | 本轮修复编译错误并补快捷键/草稿/时钟语义；整包通过 |
| `crates/x-music-app/src/responsive.rs` | 三档断点与度量，真实重排 | 2 个单测通过 |
| `crates/x-music-app/src/theme.rs` | 四套主题令牌 | 已接入；GUI 未目视验收 |
| `crates/x-music-app/src/text_input.rs` | 自绘输入、选区、IME/剪贴板/焦点、编辑快捷键 | 本轮补焦点/IME 辅助与绑定；编译通过 |
| `crates/x-music-app/src/components/pages.rs` | Library / Recent / Favorites / Local / Settings 分发 | 整包编译通过；未做截图验收 |
| `crates/x-music-app/src/components/discover.rs` | Discover 首页与 Hero | 整包编译通过；未做截图验收 |
| `crates/x-music-app/src/components/search_page.rs` | 全局搜索、分段筛选、空态 | 整包编译通过；未做截图验收 |
| `crates/x-music-app/src/components/playlist_page.rs` | 歌单详情与响应式 Hero | 整包编译通过；未做截图验收 |
| `crates/x-music-app/src/components/create_playlist.rs` | 创建歌单弹窗、校验、选歌、顺序、提交 | 本轮修未使用导入、Compact 单列；编译通过 |
| `crates/x-music-app/src/components/settings.rs` | 四主题、语言、地区、时钟预览等 | 本轮改用真实 12/24 小时预览；无磁盘持久化 |
| `crates/x-music-app/src/components/overlays.rs` | 队列、加入歌单、Toast | 编译通过；未做截图验收 |
| `crates/x-music-app/src/components/titlebar.rs` | 自绘标题栏与 `WindowControlArea` | 编译错误已修；未运行验收 |
| `crates/x-music-app/src/components/sidebar.rs` | 重建的侧栏 | 编译错误已修；视觉未验收 |
| `crates/x-music-app/src/components/player_dock.rs` | 播放栏、进度、音量、队列控制 | 本轮改为可点击/拖动平滑滑块并提升字号；音量仍为按钮 |
| `crates/x-music-app/src/components/lyrics_panel.rs` | 同步歌词面板/抽屉 | 本轮补点击 seek、跟随/滚动暂停、翻译、音质 footer；未截图验收 |
| `crates/x-music-app/src/components/mod.rs` | 共享 UI 辅助 | 本轮统一提升至 ≥11px |
| `crates/x-music-core/src/lib.rs` | 领域模型、演示数据与状态逻辑 | 7 个测试通过；无真实音频/存储 |
| `crates/x-music-i18n/src/lib.rs` | 双语消息键、地区与时钟/时长格式化 | 8 个测试通过；新增真实 12 小时制与媒体时长拆分 |
| `docs/*.md` | 功能设计、竞品基准、多语言规范 | 已跟踪，供后续实现依据 |
| `design/**` | 五张视觉概念稿、研究截图、字体与预览资产 | 已跟踪 |
| `TASK.md` | 本跨机器交接文档 | 已跟踪，本轮更新 |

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

### 7.1 编译阻塞（已修复）

原 14 个错误与 1 个警告已全部修复：`titlebar.rs` 的 `tr(...).to_string()`；`sidebar.rs` 的重复 `impl`、方法调用、消息键、`state.library` 路径、`Vec<Stateful<Div>>`、字段 `local` 等；`create_playlist.rs` 的未使用导入。修复后又暴露并解决了 4 个被遮蔽的错误（空态元素类型、`aria_parts` 字符串转换、`is_local`→`local`）。`cargo check --workspace` 现在通过，剩余约 19 个 dead-code/noop 警告不影响构建。

### 7.2 功能与国际化风险（部分已修复）

- 已修复：`format_clock_12h` 现按 `hours % 12` / 12 点归位 / 本地化 AM/PM 输出；新增 `format_media_duration`、`format_clock_24h`，`app.rs::format_time()` 不再受墙上时钟设置影响；设置页预览使用真实 12/24 小时 API。
- 已修复：新建歌单的名称/描述观察器每次变化都通知；`open_create_playlist()` 不再清空草稿（只在成功提交后清空）；Compact 下改为单列纵向滚动。
- 仍存在：Overlays 空态复用了不够准确的消息键；“加入歌单”弹窗没有“新建歌单并回填”闭环。
- 仍存在：**无持久化**——设置、歌单、收藏只在内存 `AppState`，重启回到演示数据；Crossfade 与 reduce-motion 仍是 Coming Soon。
- 仍存在：播放器是演示模拟——没有音频解码/输出、真实 seek/暂停声音、本地文件导入、在线搜索/流媒体或歌词文件解析。

### 7.3 交互与视觉细节债务（部分已修复）

- 已修复：`sidebar.rs`、`player_dock.rs`、`lyrics_panel.rs`、`mod.rs` 中低于 11px 的功能文字已统一提升到 11px。
- 已修复：`lyrics_panel.rs` 增加点击歌词 seek、滚动暂停跟随/按钮恢复、翻译开关、音质 footer；`player_dock.rs` 进度改为平滑可点击/拖动滑块。
- 已修复：全局快捷键已绑定 — 空格播放、`M` 静音、`L` 歌词、`Q` 队列、`Ctrl+K/N/,`、`Alt+←/→` 导航、`Ctrl+←/→` seek 5 秒、`Esc` 关闭顶层弹层、`Ctrl+Enter` 提交；文本框内用 `NoAction` 防止快捷键吞字，组合输入期间不触发 Esc/提交。
- 仍存在：音量仍是加减按钮，不是可拖动滑块；没有滑块 `PageUp/Home/End` 行为。
- 仍存在：模态焦点陷阱、关闭后焦点回退、列表多选/右键菜单/拖放排序/虚拟列表。
- 仍存在：“歌词/信息/相似歌曲”完整体验、模块 focus ring 的系统化实现。

### 7.4 验证与工程风险

- `cargo check --workspace` 与 `cargo test --workspace` 均通过（17 个测试，含 `responsive.rs` 2 个与新增 2 个时钟测试）。
- 已在 Windows 上用 `cargo run -p x-music-app` 实际启动，进程持续运行直到被外部终止，没有启动期 panic。
- **未做截图级视觉验收**：环境安全策略拦截了屏幕捕获，四主题 × 双语言 × 三断点、字体回退、高 DPI、拖动/滚动/窗口按钮均未可视验证；拖动进度条的坐标换算基于固定布局常量，需要实机确认。
- 快捷键的实际键盘行为未做人工逐项验证；仅编译与绑定注册通过。
- 本轮改动未提交；用户未要求 commit/push。
- 终端运行 PowerShell 时可能输出 `[ERROR] - (starship::print): Under a 'dumb' terminal`，属于环境提示，不是 Cargo/Rust 错误，可忽略。

## 8. 下一步（按优先级）

1. **视觉验收**：在本机以截图/录屏方式检查四主题 × 双语言 × 三断点、字体与高 DPI；重点确认进度条拖动换算与歌词自动滚动。
2. **补交互细节**：模态焦点陷阱与焦点回退、滑块键盘 `PageUp/Home/End`、音量拖动、列表键盘导航。
3. **补真实 P0 能力**：本地文件扫描与元数据/封面、音频解码输出、真实队列/seek/音量、磁盘配置与恢复、缺失文件/错误态；再进入 P1 合法 Provider。
4. **可选工程整理**：在用户同意时统一 rustfmt 全仓格式（会产生大范围无关 diff）。
5. **提交与发布**：在用户明确要求时 commit / push；不要把设计稿的存在误认为 Rust 工程已推送。

## 9. 继续工作时需要注意的上下文

- 用户标准很高：要国际一流的现代视觉、字体与细节；避免模板感；四套主题都必须“足够好看”，不能只做暗色主题。
- 用户要求默认窗口不要过大，且缩小时必须真实重排保持可用；当前约定是默认 `1120×720`、最小 `960×640`。
- 用户希望主 Agent 负责与用户对话、分派 worker 并汇总；本轮用户已明确要求继续完成未竟任务。若启用 worker，仍须以整个 workspace 的 `cargo check` / 测试 / 实际启动结果为准，不能只信单模块汇报。
- 当前机器为 Windows + PowerShell；Rust toolchain 固定 `1.100.1`，已安装 `rustfmt` / `clippy`。
- GPUI 0.3 平台限制结论已写入第 6 节；此前临时研究文件仅存在于原机器临时目录，换机器后应以本文件和本地依赖源码为准。
- 修改业务代码前先检查 `git status`：交接提交后工作区应干净；本轮有未提交改动，`.serena/` 由 `.gitignore` 忽略，不应误提交本地 Agent 配置或 `target/`。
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

以下源码已编译通过、GUI 也能启动，但**没有截图或人工交互验证**：

- 四主题、双语、三断点下的实际视觉；Sora/CJK 字体回退、高 DPI、960×640 最小窗口。
- `titlebar.rs` 的 Windows 窗口按钮行为和拖拽区域。
- 进度条拖动换算（基于固定布局常量推导窗口坐标），歌词自动滚动与手动滚动恢复。
- 全局快捷键与文本框 `NoAction` 的实际键盘行为。
- 新建歌单 Compact 单列布局、Toast/队列弹层的实际渲染。

以下内容已验证：

- `cargo check --workspace`、`cargo test --workspace`（17 个测试全部通过）与 `cargo run -p x-music-app`（启动无 panic）。
- `x-music-core` 7 个、`x-music-i18n` 8 个、`x-music-app` 2 个单元测试。
