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

**交接基线（2026-12-28，代码提交 `e6c5425` + 播放列表文案/滚动条交互改进/本地根目录替换未提交）：**

- `cargo check --workspace`、`cargo test --workspace --quiet` 全绿（**193 个测试**：`x-music-app` 82、`x-music-core` 44、`x-music-engine` 57、`x-music-i18n` 10；engine 含 10 项 `multiformat.rs` 集成测试），`git diff --check` 通过；`cargo fmt --all -- --check` 仍失败（历史源码未统一 rustfmt）。残余警告为 dead-code/unused，不影响构建。
- 已完成：持久化领域层/磁盘层并接入 `app.rs`；无障碍/键盘/模态焦点与队列列表导航；`TextInput` UTF-16/IME 安全修复；视觉审查收尾与四主题令牌迁移；`x-music-engine`（本地曲库扫描/进度/取消、元数据/封面/歌词解析、音频解码、cpal 真实输出与 crossfade、队列/随机/循环/seek/暂停恢复、Provider 协议/注册表）；集成提交 `009ae24` 与后续 `6601b5e` 已把引擎、本地扫描/播放、封面缓存、ToastKind、歌单库、多选/右键/拖放/虚拟列表、在线 Provider、托盘/媒体键接入应用；2026-12-25 已将默认在线源切换为社区多源 Provider（原 GD Studio 已移除）。2026-12-25 修复已提交于 f84442d：扫描部分失败保留旧曲目与歌单、核心随机/循环队列、隐藏曲目索引映射、持久化队列索引、crossfade 跨回调、输出流错误重建、LRC 溢出、翻译去重、5.1 降混、只读状态保护、退出 flush、Toast 避让、真实拼贴与禁用态、扫描取消按钮重复 a11y ID 启动崩溃。
- **已彻底移除演示数据**：无 `AppState::demo`/`Library::demo`/演示曲目/演示歌单/模拟播放兜底；首次启动、坏文件恢复与旧状态迁移后均为真实空库；历史 `state.json` 中演示曲目、6 个演示歌单和无来源本地行会在加载清洗时移除；Discover 空库显示导入/搜索入门引导。已新增 Windows 多尺寸 `.ico` 资源（`assets/x-music.ico`、`assets/x-music.rc`、`build.rs` + `embed-resource`）并接入任务栏/标题栏窗口类图标与托盘图标；exe 图标提取与运行窗口 `GCLP_HICON`/`GCLP_HICONSM` 非空已验证。
- **CUE/APE、在线缓存、最近播放与设置开关**：`x-music-engine` 支持 APE（`ape-decoder 0.3.2` 已 vendored 到 `vendor/ape-decoder` 并通过 `[patch.crates-io]` 修复 3.95–3.98/3980 熵解码分支），扫描同目录 `.cue`（UTF-8/BOM/GB18030/UTF-16，多 `FILE`）展开为独立曲目，按 `(path, start_ms)` 生成稳定本地 ID，播放引擎新增 `play_path_range`/`PlaybackEngine::play_path_range` 按 CUE 区间截取；真实 `E:\music\alan\CDImage.ape` 已用临时探针在 release 下验证首/尾区间（含 331653ms 起点）解码推进与 500ms 区间结束事件。在线音频下载后转为带 `LocalSource.cached=true` 的持久化本地曲目，使用稳定 `provider+remote` 缓存路径（兼容旧 `online-{trackid:08x}.mp3` 回退），重启/重扫保留缓存、封面 `cover_path` 持久化，已缓存或旧缓存命中时不再调用 Provider 取流；主题切换已移除 Toast（不再显示切换倒计时进度）。2026-12-28 起 `record_recent()` 底层立即更新历史，但 `XMusicApp::recent_view_ids` 在进入最近页时快照，因此当前列表顺序在重新载入最近页前不变。标题栏与 `Ctrl+,` 统一走 `toggle_settings()`：在设置页再次触发会返回上一页（无历史时回 Discover）；侧栏左下角“已同步”和设置入口已移除。主界面标题栏已移除语言切换按钮，语言仅在设置页切换。
- **社区多源在线 Provider（已提交于 f84442d）**：移除 GD Studio，`provider_community.rs` 并行搜索网易/QQ/酷狗/酷我四平台；流地址按社区线路池顺序尝试并带健康度降权和失败冷却（网易 bileizhen/qjqq/官方，QQ vkeys/yuafeng/cyapi，酷我 nmobi/mobi/anti/海棠，酷狗 kxwa/cyapi/官方）；歌词/封面优先平台接口，酷我歌词/封面用网易或 QQ 同名匹配兜底；缓存支持 mp3/flac/m4a 等扩展名自动识别。
- **2026-12-28 新增完成**：§4.3 七项界面交互修改已实现（新建歌单精简、150ms 延迟的统一右下角操作进度、最近页快照刷新、双击播放、侧栏底部入口移除、随机合并进列表循环按钮、本地页移除“本地曲库已就绪”大图标/提示）；新增 `crates/x-music-engine/tests/multiformat.rs` 10 项真实多格式集成测试并修复 WavPack 多声道/CAF/MP4 Opus 扫描元数据。已用 UIA/Win32 + PrintWindow OCR 做 960/1120 有限冒烟（启动、新建歌单、合并模式、本地/队列双击、最近页延迟刷新、在线搜索进度卡）。
- **虚拟列表滚动修复（已提交于 e6c5425）**：音乐库/本地音乐共享的 `track_table()` 虚拟列表误把 GPUI 向下滚动的负 `ScrollHandle.offset().y` 当作 0，导致滚动后只显示前 19 行。`scroll_top_from_offset()` 换算正向距离后，音乐库/本地音乐（以及共用 `track_table` 的歌单/搜索/最近/收藏）滚动时持续更新行范围；UIA 已验证顶部/中段/底部显示完整。
- **统一主题化滚动条（已提交于 e6c5425）**：GPUI 默认不绘制滚动条；新增 `crates/x-music-app/src/components/scrollbar.rs` 的 `vertical()`、`thumb_metrics()`，以及 `XMusicApp` 的全局 `ScrollbarDragState` 拖动处理。已接入主内容区（覆盖音乐库/本地音乐/歌单/搜索/最近/收藏/歌单库）、侧栏歌单、队列抽屉、歌词面板、添加到歌单弹窗、新建歌单候选/已选/详情/Compact 弹窗滚动区；支持轨道点击、角色 `ScrollBar`、双语标签与拖动滑块。UIA 已实测主内容/队列/新建候选滚动条出现，主内容轨道点击与滑块拖动可移动列表。
- **最新未提交修复（2026-12-28）**：用户要求将“播放队列”文本统一改为“播放列表”，并反馈播放列表滚动条不起作用。i18n 已将 `PlayerQueue`/`QueueEmptyTitle`/`QueueEmptyBody`/`A11yCloseQueue` 中英文同步改为播放列表语义；`scrollbar.rs` 将命中区加宽至 14px、滑块加宽至 8px 并提高对比度，增加 `.occlude()` 及滚动条自身的 mouse move/up 处理，保留根节点拖动兜底。UIA 已验证播放列表标题/关闭按钮文案，以及滚动条轨道点击、滑块拖动均能移动列表。
- **本地扫描替换语义（最新未提交）**：用户明确要求重新选择文件夹不要追加而是替换，效果等同于重新扫描所选目录。`XMusicApp::start_local_scan()` 现在把传入 roots 作为权威集合；`choose_local_folder()` 选择新目录后替换旧 `local_roots`；`rescan_local_library()` 显式重扫当前 roots。扫描完成后旧根目录曲目、歌单引用、最近和队列统一清理；同路径保留原 ID/喜欢/添加时间，在线缓存保留；取消或失败保护语义不变。新增核心回归测试 `replacing_local_roots_removes_previous_tracks_and_references`；真实原生选择器未人工跑。
- **GUI 仍未完成完整人工验收**：社区 Provider 的临时引擎探针已实测四平台搜索/320k 取流/歌词/封面/下载；真实窗口冒烟有限，四主题 × 双语 × 三断点完整视觉、应用内在线播放/缓存重启离线复用、真实 CUE 区间 UI 播放/seek、多选/右键/拖放/虚拟列表、键盘/IME/读屏、托盘菜单/媒体键、全多格式人工听音仍待确认。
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
| `crates/x-music-core/src/lib.rs` | 领域模型（`Track`、`LocalSource`、`LyricLine`、`Playlist`、`PlaybackSession`、`AppState` 等）、本地曲库同步、状态变换、搜索/播放/历史逻辑与单测；无演示数据。UI 状态不要塞进这里。 |
| `crates/x-music-core/src/persistence.rs` | schema v1 `PersistedState`、`restore_state`/`sanitize_state`、版本拒绝与状态清洗（含 `local_roots`/`local_sources`）；只做纯数据持久化，不做磁盘 I/O。 |
| `crates/x-music-engine/src/` | 独立引擎 crate：`library.rs` 本地扫描/进度/取消/标签/歌词/封面读取与曲库合并，`lyrics.rs` 歌词解析，`playback/` 解码与 cpal 输出/crossfade/队列/事件，`provider.rs` 在线 Provider 协议/注册表与 `download_url_to_file`，`provider_community.rs` 社区多源 Provider（四平台搜索与社区线路回退），`error.rs`。当前支持 16 种格式（Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf/Ape/Opus/WavPack/Musepack/Matroska/MP1/MP2）。`tests/multiformat.rs` 为 10 项真实多格式集成测试。 |
| `crates/x-music-i18n/src/lib.rs` | `Locale::{ZhHansCn, EnUs}`、`Region::{ZhCn, EnUs, EnGb}`、`MessageKey`、`tr`/`trf`、数量/日期/时长格式化；crate 顶部 `#![forbid(unsafe_code)]`。 |
| `crates/x-music-app/src/main.rs` | GPUI 启动、注册打包的 Sora 字体、窗口选项。透明自绘标题栏、`app_owns_titlebar_drag: true`。窗口/任务栏图标由 exe 资源 ID 1（`build.rs` + `assets/x-music.rc`/`.ico`）提供，GPUI Windows `load_icon()` 自动加载。 |
| `crates/x-music-app/src/app.rs` | `XMusicApp` 状态与动作入口（路由、播放、收藏、主题/语言/地区、弹窗、Toast、根布局、250ms 计时、持久化加载/自动保存/退出 flush、模态焦点与焦点注册、`PlaybackEngine` 接线、本地文件夹选择/后台扫描进度/取消/事件轮询、多选/右键/拖放/批量状态、Provider 偏好、托盘命令轮询与文案同步）。组件通过它读写状态，不要另起平行状态源。 |
| `crates/x-music-app/src/system.rs`（本轮新增） | Windows 系统集成：独立线程隐藏消息窗口、托盘图标/菜单（加载 exe 图标资源 ID 1）、全局媒体键；命令经 channel 到 `app.rs` 轮询，中英文文案由 app 推送；仅 Windows 目标使用 `windows-sys`，退出清理托盘图标与热键。 |
| `crates/x-music-app/src/a11y.rs`（本轮新增） | 稳定 `FocusKey`、`FocusRegistry`、`is_activation_key`；焦点句柄按业务 key 跨渲染持久保存。 |
| `crates/x-music-app/src/storage.rs`（本轮新增） | 磁盘加载/保存、坏文件隔离备份、原子写入、Windows 锁重试、节流自动保存与退出 flush（`PersistenceManager`）。 |
| `crates/x-music-app/src/operations.rs` | `OperationTracker`/`OperationKind`/`operation_segments`：统一右下角操作进度，150ms 延迟显示、瞬时操作不显示进度条。 |
| `crates/x-music-app/src/components/scrollbar.rs` | 主题化垂直滚动条（轨道/滑块/拖动/无障碍）与 `thumb_metrics()` 单测；由各滚动容器包装后调用。 |
| `crates/x-music-app/src/theme.rs` | 四套主题颜色/材质/阴影/字体角色令牌；组件只消费令牌。 |
| `crates/x-music-app/src/responsive.rs` | `Breakpoint`、`LayoutMetrics`、`layout_for_width(width)`；实际度量类型名是 **`LayoutMetrics`**，不要在组件另造 `ResponsiveMetrics` 或重复为 `XMusicApp` 写 `metrics()`。 |
| `crates/x-music-app/src/text_input.rs` | 自绘 `TextInput` 实体、选区、剪贴板、UTF-8/UTF-16 偏移转换、IME/焦点与 ARIA 基础。修改时优先保持 IME 与选区安全。 |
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
- `theme.rs` 已新增 `text_tertiary` 并通过四主题背景/面板 ≥4.5:1 对比度单测；功能辅助文字应使用 `text_tertiary` 或更强令牌，`text_faint` 仅用于装饰/禁用。功能性 `text_faint` 已迁移完成，剩余少量装饰用途，视觉验收待实机确认。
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
- 持久化保持单向边界：`x-music-core::persistence` 负责纯数据快照与清洗，`storage.rs` 负责磁盘 I/O、隔离备份、原子替换与重试，`app.rs` 只做生命周期接线。当前仅支持 schema v1 并明确拒绝未知版本；迁移策略实现前不得静默覆盖不兼容文件。
- Windows 标题栏继续使用 GPUI 的 `WindowControlArea::{Drag, Min, Max, Close}` 与 `app_owns_titlebar_drag: true`。已核对的 GPUI 0.3 Windows 后端限制：`start_window_move`、`titlebar_double_click` 未实现，`zoom_window()` 未确认能可靠切换最大化/还原；不要回退到这些 API，除非在当前 Windows 版本上重新验证并记录结论。
- `text_input.rs` 的输入法和选区逻辑是高风险区：保持 `marked_range` / IME 组合态保护；组合输入期间不触发提交、搜索、播放或抢用 `Enter`/`Esc`/方向键。主题/语言变化优先通过 `sync_text_inputs` 原地更新样式与占位符，不重建 `Entity<TextInput>`。
- GPUI 相关疑问先查 vendored/本地依赖源码和官方文档，再写 API；不要凭旧版 GPUI 记忆猜测方法签名。
- 注意区分“设计契约”与“当前已实现”：全局快捷键与 IME 守卫、模态焦点陷阱/归还、`Esc`/`Ctrl+Enter`、滑块键盘操作与音量拖动、列表多选、右键菜单、拖放排序、批量操作、虚拟列表、社区多源在线搜索/播放/歌词/封面（网易/QQ/酷狗/酷我聚合，界面不显示 Provider 名称/卡片/来源标签）、托盘/媒体键已实现但多数未人工验收；Windows SMTC/任务栏缩略图未实现。GPUI 0.3 当前没有 `aria_disabled` / `aria_invalid` / `aria_hidden` / live-region 便捷 API；`Div::on_click` 不自动聚焦；全局 `Space` 绑定会抢走聚焦控件的原生激活，当前改用 IME/文本/模态守卫下的原始按键兜底。修改键盘/焦点逻辑前先查本地 GPUI 源码并实测。

## 7. 国际化与排版规则

- 所有用户可见文案必须走 `x-music-i18n` 的 `MessageKey` + `tr` / `trf`；组件内禁止硬编码中英文可见字符串、错误提示或无障碍名称。
- 首发仅维护 `zh-Hans-CN` 与 `en-US`。修改任一文案时同步更新两份字典，并检查对应布局在两种语言下不溢出、不截断关键含义。
- 界面语言（`Locale`）控制文案与字体回退；地区格式（`Region`）控制日期、时间、数字、计数等格式，两者不得耦合。
- 已修复/改进：`format_clock_12h` 真实 12 小时制/AM-PM、`format_clock_24h` 与 `format_media_duration` 媒体时长拆分，并有单测；组件中大部分 `" · "`、`" ms"`、`bit`/`kHz` 硬编码拼接已清理。仍残留少量组合拼接（如 `pages.rs`/`discover.rs` 的专辑、音质或歌单数量），应复用 `CombinedArtistAlbum`、`CombinedQualitiesTracks`、`CombinedPlaylistsTracks`、`AudioQualityRate` 等现有键；后续新增格式逻辑优先放在 `x-music-i18n` 并补单元测试，不要只改界面显示层。
- 当前仍缺真实 Windows 上的 CJK 字体回退、双语长文案断行与地区格式显示验收；不要在未实机确认前宣称排版已完成。
- 用户可见文案若涉及长字符串或复数/计数，按现有 `trf`/数量格式化模式扩展，保持英文语法正确。

## 8. 修改与工程纪律

- 编辑文件使用 `apply_patch`；不要用其他打补丁方式或脚本批量重写业务代码。保持现有代码风格，改动最小且聚焦任务。
- 不修无关 bug，不做未被要求的大重构；若发现阻塞或风险，在最终汇报和 `TASK.md` 中说明。
- 当前 workspace 可编译且全量单测通过（仍有 dead-code/unused 警告）；不允许通过删除功能、注释/跳过测试、吞异常或空实现让检查“变绿”。持久化改动必须保持坏文件隔离与旧数据保护。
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
- 当前基线（2026-12-28）：`cargo check --workspace`、`cargo test --workspace --quiet` 全绿，测试为 `x-music-app` 82 个、`x-music-core` 44 个、`x-music-engine` 57 个（含 10 项 `multiformat.rs` 集成测试）、`x-music-i18n` 10 个（共 193 个）；`git diff --check` 通过；`cargo fmt --all -- --check` 仍失败（历史源码未格式化）。
- UI 改动不能只凭“能编译”宣称完成：必须在 Windows 上实际启动 `cargo run -p x-music-app`，至少人工检查 960×640、1120×720、>=1360 宽度，四套主题，简体中文/English，以及滚动、hover、focus、弹窗、歌词、播放条、多选/右键/拖放/虚拟列表、键盘/IME/屏幕阅读器状态、托盘/媒体键行为。**当前已完成编译/单测/真实多格式引擎集成测试/真实 WAV 与 APE 区间引擎播放/`E:\music` 297 首扫描/960×640 与 1120×720 UIA/OCR 有限冒烟；完整 GUI 视觉/听觉/在线缓存重启/托盘菜单/媒体键/IME 人工验收仍未完成**。
- 不要编造验证结果；若因编译阻塞或环境限制没运行某项验证，明确写出“未验证”。

## 10. Git 与交接工作流

- 当前分支 `main`，跟踪 `origin/main`。最近提交：`6601b5e feat: complete feature pass and add online provider`、`db31ffb docs: update handoff baseline after playback integration`、`009ae24 feat: wire local library scanning and playback into app`、`523bcec feat: add engine crate for local library, lyrics and playback`。
- 2026-12-28 已提交 `e6c5425 fix: repair virtual track scrolling and add themed scrollbars`（虚拟列表滚动修复、统一滚动条与交接文档）；前序 `11ae64c` 为七项交互修改/多格式集成测试/扫描层修复；当前工作区有未提交的播放列表文案、滚动条交互改进、本地根目录替换逻辑及交接文档更新；后续提交前检查 staged 内容，勿带 `target/`、`.serena/` 或临时文件。
- `TASK.md` 是权威交接文档；恢复或暂停工作时先核对它与实际 `git status` / `git diff` / 编译结果是否一致。
- 恢复开发建议顺序（以 `TASK.md` 的优先级为准）：先做 Windows GUI 实机验收（空库入门、本地文件夹扫描/进度/取消、真实播放/暂停/seek/音量/切歌/crossfade、真实封面、歌词纯文本/同步/翻译、多选/右键/拖放/虚拟列表、Toast/歌单库页、键盘/IME/焦点、四主题/双语/三断点、托盘/媒体键）→ 持久化重启/权限/异常退出实测 → 人工验收在线搜索/播放/下载/歌词/封面与断网/限流重试（界面不得显示来源/Provider）；`cargo fmt` 全仓整理仅在用户同意后做。
- 暂停交接时不要改业务代码；更新 `TASK.md` 记录目标、已完成/未完成、主要文件、技术决策、已知问题、验证状态、下一步与未验证清单，最后检查 `git status` / `git diff`。
- 多 Agent 协作时明确文件写集，避免多个 worker 同时改共享文件（`app.rs`、`components/mod.rs`、`pages.rs` 等）；主 Agent 负责集成与最终验证。此前 Orca worker 均已停止，不要自动恢复，除非用户明确要求。
