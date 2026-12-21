# X-MUSIC 开发交接

> 更新时间：2026-12-21（Asia/Shanghai）
>
> 当前状态：**已暂停新功能，交接文档已整理**。`cargo check --workspace` 与 `cargo test --workspace` 全绿（**96 个测试**），`git diff --check` 通过；`cargo fmt --all -- --check` 历史基线失败且本轮未重排。当前仍是演示数据 UI + 250ms 模拟播放，**本轮未启动 Windows GUI，未做人工键盘、IME、屏幕阅读器或持久化重启验收**；改动尚未 commit/push。

## 1. 当前任务目标

打造一个 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈固定：Rust 1.100.1（edition 2024）+ GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 视觉目标：参考国际一流播客/音乐播放器与现代设计网站，不做模板化风格；四套一等主题为 **Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono**。
- 国际化：首发固定 **简体中文 `zh-Hans-CN` + English `en-US`**，界面语言与地区格式独立，全部用户可见文案/无障碍名称走 `x-music-i18n`。
- 核心闭环：搜索歌曲与歌单、自定义创建和管理歌单、播放控制与队列、同步歌词（逐行/点击 seek/翻译入口）、音乐库/最近/收藏/本地音乐。
- 窗口与重排：默认约 **1120×720**、最小 **960×640**；按断点真实重排，禁止整页 transform 缩放。
- 产品阶段：先完成可演示、可验收的本地优先桌面 MVP，再补真实本地音频引擎、持久化端到端与合法在线 Provider；P0 不依赖网络或账号，不在业务层写死平台。

## 2. Git 快照与跨机器继续

核对时间：2026-12-21。当前分支 `main`，跟踪 `origin/main`，HEAD 为 `9fb51d8`。

```text
最近提交：
  9fb51d8 feat: fix app build and polish playback, lyrics and i18n
  dfe5bd0 docs: expand README and add agent guide
  89e774c chore: checkpoint Rust GPUI skeleton and handoff
  b834d88 design: add five music player UI concept studies
  91bb3f0 first commit

工作区：23 个已修改文件 + 3 个未跟踪源码文件，未 commit/push
  已修改：
    AGENTS.md、Cargo.lock、TASK.md
    crates/x-music-app/src/{app,main,responsive,text_input,theme}.rs
    crates/x-music-app/src/components/{create_playlist,discover,lyrics_panel,mod,overlays,pages,player_dock,playlist_page,search_page,settings,sidebar,titlebar}.rs
    crates/x-music-core/{Cargo.toml,src/lib.rs}
    crates/x-music-i18n/src/lib.rs
  未跟踪（必须纳入交接/提交）：
    crates/x-music-app/src/a11y.rs
    crates/x-music-app/src/storage.rs
    crates/x-music-core/src/persistence.rs
```

**工作区是这些改动唯一的完整副本，远端只有 `9fb51d8` 及之前的内容。** 切到其他机器有两种方式：用户明确要求后检查 staged 内容并 commit/push；或完整复制工作区（包括上述 3 个未跟踪源码文件），不要只复制 `git diff`。提交时不要带入 `target/`、`.serena/`、IDE 配置、日志或临时文件。交接整理只更新了 `TASK.md` 与 `AGENTS.md` 文档，没有修改业务代码。

## 3. 已完成的工作

### 3.1 产品设计与资料

- `docs/functional-design.md`：产品愿景、P0/P1/P2 边界、信息架构、视觉/交互契约、搜索/歌单/播放/歌词验收标准。
- `docs/competitive-benchmark.md`：Spotify、Apple Music、TIDAL、Qobuz、Deezer、YouTube Music 与桌面/本地播放器基准。
- `docs/internationalization.md`：双语、字体回退、地区格式、IME、排版与验收规范。
- `design/`：五张概念稿、响应式研究资产与研究截图；`docs/`、`design/`、`README.md` 本轮未改，是已跟踪产品资产。

### 3.2 Rust / GPUI 骨架、响应式与主题

- Workspace 分为 `x-music-app`（GPUI 界面）、`x-music-core`（领域/状态/演示数据/持久化快照）、`x-music-i18n`（双语与格式化）。
- `main.rs` 使用 `gpui_platform::application().run`，注册 Sora 字体，默认窗口 1120×720、最小 960×640，透明自绘标题栏与 `app_owns_titlebar_drag: true`。
- `responsive.rs` 三档断点：Compact `<1120`（64px 图标侧栏、286px 歌词 overlay 抽屉）、Medium `1120..1359`（196px 侧栏、272px inline 歌词栏）、Wide `>=1360`（224px 侧栏、306px inline 歌词栏）。
- `responsive.rs` 已新增 `layout_for_size(width, height)`、`dense_height = height > 0 && height < 720`、`default_lyrics_open(breakpoint)`（仅 Wide 默认展开，Compact/Medium 默认收起）及单测；**组件尚未全面消费 `dense_height`**。
- `theme.rs` 四主题令牌已接入；新增 `text_tertiary`，并补四主题 `text/text_muted/text_tertiary/warning` 在 bg/panel ≥4.5:1 的对比度单测；增强 Editorial Mono 表面/边框层级，并让 `accent_shadow()` 在 Editorial 回退到 `soft_shadow()`。**组件尚未全面从 `text_faint` 迁移到 `text_tertiary`**。
- `app.rs` 建立 `XMusicApp` 单一状态容器：路由/前进后退、播放队列、250ms 模拟计时、收藏、主题/语言/地区、创建/加入歌单、队列抽屉、Toast、持久化生命周期、焦点/模态管理。

### 3.3 界面模块与产品闭环

- 旗舰页面：Discover（`discover.rs`）、全局搜索（`search_page.rs`）、歌单详情（`playlist_page.rs`）。
- 次级页面：Library / Recent / Favorites / Local / Settings 分发与共享组件（`pages.rs`、`settings.rs`）。
- 弹层：新建歌单（`create_playlist.rs`）、队列/加入歌单/内联新建并加入/Toast（`overlays.rs`）。
- 常驻外壳：标题栏（`titlebar.rs`）、侧栏（`sidebar.rs`）、播放栏（`player_dock.rs`）、歌词面板与 Compact 抽屉（`lyrics_panel.rs`）、共享辅助（`components/mod.rs`）。
- 已实现“加入歌单”弹层内联新建并立即加入目标曲目；队列、添加选择器、创建候选、缺失/空歌单使用独立语义空态，不再误用搜索无结果文案。

### 3.4 无障碍、焦点与键盘（B1–B4b + 队列/列表补强）

- 新增 `a11y.rs`：`FocusKey::{Named, Scoped}` 以业务身份标识控件；`FocusRegistry` 跨渲染/主题/语言/断点持久保存 `FocusHandle`；`is_activation_key` 处理 Enter/Space 并忽略重复键与命令修饰键。
- `components/mod.rs`：`A11yState`、`accessibility_id_for_key`、`AccessibleControl::a11y / a11y_activate`；焦点环使用 `theme.accent` 1px 边框 + 2px spread 阴影，不覆盖背景色。共享按钮、曲目行、歌单卡、曲目表及 Library/Collection/Local 页面已迁移。
- 外壳：标题栏、侧栏、播放栏、歌词面板接入稳定 `FocusKey`、Role/ARIA 与 Enter/Space 激活；修复音量拖动误用 seek 状态（独立 `volume_dragging`）；侧栏歌单 focus id 使用 `playlist.id.0` 去重；歌词行支持点击 seek、跟随/暂停跟随、翻译切换、本地化音质 footer，`close_lyrics` 归还焦点。
- 页面：Discover/Search/Playlist CTA、筛选组（方向键/Home/End 移动）与空态接入无障碍；Settings 使用 Radio/Switch 语义与方向键/Home/End；Create Playlist 候选 CheckBox/移除/错误 alert；Overlays 队列、添加歌单 ListBox、内联输入与 Toast 键盘关闭。
- 模态生命周期：持久 `ModalFocusKey`/handles、打开时记录触发焦点、Tab/Shift+Tab 在最顶层模态内循环、背景快捷键隔离、关闭/提交后按帧校验归还触发焦点或回到 `main_focus`。
- 队列关闭焦点：`close_queue` 统一覆盖关闭按钮、背景点击、Esc 与全局快捷键，通过 next-frame 调度 + epoch 防止陈旧归还；仅当队列仍关闭、无模态/紧凑歌词抽屉且目标仍渲染时归还，播放条 `toggle_queue` 走 pending 路径。
- 列表键盘导航：队列行与创建歌单候选列表支持 ArrowUp/ArrowDown/Home/End，移动后将目标行 `scroll_to_item` 并聚焦；重复曲目按位置区分 focus key；共享 helper 为 `ListFocusMove`、`list_focus_move_for_key`、`list_focus_target`，已补纯函数单测。
- 全局快捷键：`Space` 不再绑定为全局 `TogglePlayback`（避免抢聚焦控件原生 Space），改为 IME/文本焦点/模态守卫下的原始按键兜底；保留 M/L/Q、Ctrl+K/N/,、Alt+←/→、Ctrl+←/→、Esc/Ctrl+Enter 等 IME 保护。

### 3.5 TextInput 与国际化

- `text_input.rs`：`tab_stop(true)`、`focus_and_select_all` 清 `marked_range`、UTF-8 字节偏移与 GPUI UTF-16 code-unit 双向转换、字素边界安全选区、IME 组合态保护、ARIA setter，新增 5 个单测。
- `x-music-i18n`：集中 `MessageKey`、`tr`/`trf`、数量/日期/时长/12h/24h 格式化；本轮补 29 个双语无障碍/单位键与占位符测试；真实 12 小时制/AM-PM、24 小时制与媒体时长拆分已有单测。
- 组件已清理大部分 `" · "`、`" ms"`、`bit`/`kHz` 硬编码拼接；已有可复用键 `CombinedPlaylistsTracks`、`CombinedArtistAlbum`、`CombinedQualitiesTracks`、`AudioQualityRate`、`SidebarPlaylistPlaying`。仍有少量硬编码组合待清理，见 §4。

### 3.6 持久化（领域层 + 磁盘层 + App 接线）

- `crates/x-music-core/src/persistence.rs`（新增）：schema v1 `PersistedState`、`restore_state`/`sanitize_state`，清洗曲库、播放会话、设置与导航历史；恢复后不自动播放；未知 schema 版本明确拒绝；`crossfade_ms` 夹取到 3000ms；新增 14 个单测。
- `crates/x-music-app/src/storage.rs`（新增）：默认路径 `%APPDATA%\X-MUSIC\state.json`（含 XDG/HOME/当前目录回退）；坏 UTF-8/JSON 隔离为不覆盖备份；唯一临时文件 + `sync_all` + 替换；Windows 瞬态锁重试；不可读旧文件覆盖前保留备份；`PersistenceManager` 以上次已保存 JSON 为基线，1000ms 节流自动保存、失败后 5000ms 重试、`flush` 退出保存；新增 15 个单测。
- `app.rs` 已接线：`new()` 加载存储并创建管理器，250ms tick 推进自动保存并在失败时显示本地化 Toast，`on_app_quit` 调用 `flush`，启动时对默认恢复/读取失败显示 Toast。真实 Windows 磁盘/重启仍待验收。

### 3.7 核心数据与测试现状

- `x-music-core`：10 首演示曲目、6 个演示歌单、播放状态机、随机/循环、队列、历史栈、中英搜索、歌词当前行选择、创建/加入/喜欢歌单、持久化快照；21 个单测。
- `x-music-i18n`：`Locale`、`Region`、`MessageKey`、`tr`/`trf`、数量/日期/时长/12h/24h 与占位符测试；10 个单测。
- `x-music-app`：65 个单测（含 `a11y` 3、`storage` 15、`text_input` 5、响应式/主题/滑块/列表导航/模态/设置/弹层等）。

## 4. 尚未完成的工作

### 4.1 已知视觉审查遗留项（下一轮优先收尾）

只读视觉审查的遗留问题已在源码中核对，关键项如下（审查临时文件不在仓库，勿依赖）：

- [ ] `pages.rs`：`playlist_grid_columns` 仍按 `1000/700/400` 阈值分列，计划调整为更紧凑的 `800/560/380` 或等效方案；`playlist_card` 仍有常驻 pinned/liked 徽章、播放键绝对定位跨压封面、信息区 `min_h(132)` + `justify_between()`、封面未 clamp、缺 pressed/当前播放歌单态、curator/updated 仍用 `text_faint`。
- [ ] `pages.rs::track_table`：`show_quality` 仍要求 `content_w >= 840`（计划约 560），行高 56/封面 40 未按 `dense_height` 调 48/36；`artist · album` 与 `render_local` 组合仍硬编码；序号仍 `text_faint`；`filter_pill` 未选中计数、`section_heading` meta 仍 `text_faint`。
- [ ] `discover.rs`：尚未定义/消费 `dense_height`；Hero、操作按钮、meta/source/hi-res chip 尺寸未按 640 高收紧；section meta 仍 `text_faint`；音质 `{bit_depth}/{sample_rate}` 与歌单数量组合仍硬编码（可复用 `AudioQualityRate`、`CombinedPlaylistsTracks`）。
- [ ] `playlist_page.rs`：尚未消费 `dense_height` 收紧 Hero/标题/padding/info gap/描述行数；Medium/Compact 封面尺寸关系仍待修正并抽纯函数测试；`state_chip`/`toggle_action` 固定尺寸。
- [ ] `components/mod.rs`：旧横向 `playlist_card`（约 542 行起）已无调用方但未删除，产生 dead-code 警告并可能造成设计基线漂移；多处功能性 `text_faint`（约 294/357/422/441/459 行）未替换。
- [ ] 其余组件仍有多处 `text_faint`（约 70 处，分布在 `app.rs`、`sidebar.rs`、`player_dock.rs`、`lyrics_panel.rs`、`search_page.rs`、`overlays.rs`、`settings.rs`、`create_playlist.rs`、`titlebar.rs` 等）；需逐项区分功能性文字（改 `text_tertiary`）与纯装饰图标/圆点/背景（可保留 faint）。
- [ ] 视觉/产品债务：Library 缺“所有歌单”集合路由/排序/筛选；Toast 固定成功样式，缺 `ToastKind`（success/info/warning/error）与失败重试；卡片/列表禁用态仅 opacity、嵌套交互与焦点策略待收敛；截断标题缺 Tooltip/完整名称入口；CJK/拉丁字体回退与等宽/tabular 数字策略未系统化。

### 4.2 验收与功能缺口

- **Windows GUI 实机验收**：四主题 × 双语 × 三断点（960×640、1120×720、≥1360）、Sora/CJK 回退、高 DPI、滚动、hover/pressed/focus/disabled、标题栏按钮/拖动、Compact 歌词抽屉、模态/Toast/内联新建，全部未做。
- **人工键盘/IME/屏幕阅读器验收**：Tab/Shift+Tab、Enter/Space、Esc、Ctrl+Enter、全局快捷键、真实中文 IME 组合/候选/提交/取消、AccessKit 在 Windows 实际输出均未验证。
- **焦点细节**：`FocusRegistry` 的 prune/remove 方法已实现但未接入；队列/候选已支持方向键/Home/End，但仍是逐项 tab stop 而非 roving focus，PageUp/PageDown 未实现；无曲目时播放条部分缓存控件仍可能可 Tab 聚焦（激活为安全 no-op）；GPUI 0.3 无 `aria_disabled` / `aria_invalid` / `aria_hidden` / live region 便捷 API。
- **持久化端到端**：未验证真实 Windows 跨进程重启、退出 flush 是否总能执行、坏文件隔离/备份、只读权限、杀毒瞬时锁、异常退出遗留 `.tmp`、多进程竞争；无启动期 `.tmp` 清理器；仅支持 schema v1，不迁移旧版本。
- **真实本地 P0**：无本地文件扫描/导入、标签/封面读取、真实音频解码/输出、真实 seek/暂停/音量、真实队列驱动、缺失文件错误态、Windows 媒体键/托盘。
- **P1 与高级交互**：无合法在线 Provider（搜索/流媒体/歌词/下载）与能力降级、歌词文件解析；未实现列表虚拟化、多选、右键菜单、拖放排序、批量操作；`reduce_motion` 与 `crossfade` 仅持久化，标为 Coming Soon，无真实动画/音频交叉淡化。
- **工程整理**：`cargo fmt --all -- --check` 历史基线失败，本轮未统一格式；残余 dead-code/unused 警告待按需清理。
- **提交与发布**：当前全部改动未 commit/push，仅在用户明确要求时处理。

## 5. 修改过的主要文件及目的

| 路径 | 修改/存在目的 | 当前状态 |
| --- | --- | --- |
| `Cargo.lock`, `crates/x-music-core/Cargo.toml` | 为 `x-music-core` 引入 `serde_json = "1.0"` 支持持久化 JSON | 已更新，全量测试通过 |
| `crates/x-music-core/src/lib.rs` | 领域模型补 `Default`/`#[serde(default)]`、模块导出与持久化派生 | 21 个核心测试通过；仍为演示数据 |
| `crates/x-music-core/src/persistence.rs`（新增） | schema v1 快照、序列化/恢复、版本拒绝、状态清洗、14 单测 | 已编译测试；跨进程未实测 |
| `crates/x-music-i18n/src/lib.rs` | 29 个双语无障碍/单位键、真实 12/24 小时与媒体时长、格式测试 | 10 个测试通过；仍有少量组件硬编码 |
| `crates/x-music-app/src/main.rs` | 注册 `a11y`/`storage`；Space 改原始按键兜底与 IME/模态守卫 | 编译通过；未人工键盘验收 |
| `crates/x-music-app/src/app.rs` | 状态/动作；持久化接线；FocusRegistry；模态陷阱/归还；队列 next-frame 焦点归还；列表导航 helper；音量拖动；内联新建 | 含在 65 个 app 测试内；GUI 未启动 |
| `crates/x-music-app/src/a11y.rs`（新增） | 稳定 `FocusKey`、`FocusRegistry`、`is_activation_key` 与 3 单测 | 编译通过；AccessKit 未实测 |
| `crates/x-music-app/src/storage.rs`（新增） | 磁盘加载/保存、坏文件隔离、原子写入、Windows 锁重试、自动保存、15 单测 | 编译测试通过；真实磁盘/重启未验收 |
| `crates/x-music-app/src/responsive.rs` | 新增 `layout_for_size`/`dense_height`/`default_lyrics_open` 与单测 | 单测通过；组件尚未全面消费 |
| `crates/x-music-app/src/theme.rs` | 新增 `text_tertiary`、对比度单测、Editorial 表面/阴影语义 | 单测通过；组件迁移未完成、视觉未验收 |
| `crates/x-music-app/src/text_input.rs` | tab stop、UTF-8/UTF-16/字素安全、IME `marked_range`、ARIA、5 单测 | 编译测试通过；真实中文 IME 未验收 |
| `crates/x-music-app/src/components/mod.rs` | `A11yState`/`AccessibleControl`、焦点环、共享组件迁移 | 编译测试通过；旧 `playlist_card` 与 faint 仍待清理 |
| `crates/x-music-app/src/components/titlebar.rs` | 按钮语义/焦点/当前值/禁用，保留原生 `WindowControlArea` | 编译通过；实际按钮/拖动未验收 |
| `crates/x-music-app/src/components/sidebar.rs` | 导航/新建/歌单焦点与语义、focus id 去重、滚动句柄 | 编译通过；Compact 可辨认性与视觉未验收 |
| `crates/x-music-app/src/components/player_dock.rs` | 控制/滑块语义与键盘、独立 `volume_dragging`、滑块单测 | 编译测试通过；拖动/读屏未验收 |
| `crates/x-music-app/src/components/lyrics_panel.rs` | 歌词行/关闭/翻译/跟随无障碍、seek/跟随滚动、音质本地化、焦点归还 | 编译通过；滚动/抽屉/焦点环未验收 |
| `crates/x-music-app/src/components/discover.rs` | Hero/来源 chip/操作/CTA 无障碍与键盘激活 | 编译通过；dense/对比度/i18n 遗留见 §4 |
| `crates/x-music-app/src/components/search_page.rs` | 筛选 TabList 方向键/Home/End、空态/CTA/直接操作语义 | 编译通过；真实输入/键盘未验收 |
| `crates/x-music-app/src/components/playlist_page.rs` | 歌单操作/返回/空态/缺失态无障碍，保留 `TrackPlayContext::Playlist` | 编译通过；布局/封面/键盘未验收 |
| `crates/x-music-app/src/components/pages.rs` | Library/Recent/Favorites/Local 共享控件、卡片、表格、空态无障碍 | 编译通过；网格/卡片/表格视觉遗留见 §4 |
| `crates/x-music-app/src/components/settings.rs` | Radio/Switch/方向键导航、单位本地化、设置持久化 | 编译测试通过；实际交互未验收 |
| `crates/x-music-app/src/components/create_playlist.rs` | 模态焦点、候选 CheckBox/移除、方向键/Home/End + `scroll_to_item` | 编译测试通过；实际陷阱/导航未验收 |
| `crates/x-music-app/src/components/overlays.rs` | 队列抽屉、加入歌单 ListBox、内联新建、队列行键盘导航、Toast Status | 编译测试通过；实际叠层/读屏未验收 |
| `TASK.md`, `AGENTS.md` | 2026-12-21 交接、基线同步与遗留项记录 | 仅文档更新，不含业务代码 |
| `docs/`, `design/`, `README.md` | 既有产品规范、竞品/双语文档与视觉资产 | 本轮未改 |

## 6. 当前实现思路和重要技术决策

1. **本地优先、演示数据先行，单一事实来源。** 当前 `AppState::demo()` 提供 10 首演示曲目与 6 个演示歌单，所有界面状态与动作以 `XMusicApp` + `AppState` 为准，不另起平行状态源；播放进度仍由 250ms 计时器模拟。先保证信息架构、交互闭环、主题/双语文案与可测试的纯逻辑，再替换为真实音频与本地库。
2. **遵循 GPUI 原生组件模型。** 组件统一入口为 `render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>)`；主题/语言切换通过 `sync_text_inputs` 原地更新 `TextInput` 样式与占位符，不重建 `Entity<TextInput>`，避免丢失选区、IME 状态、焦点、队列或输入草稿。
3. **持久化严格分层。** `x-music-core::persistence` 只负责 schema v1 快照、序列化/恢复、版本拒绝与状态清洗；`storage.rs` 只负责磁盘加载/保存、坏文件隔离备份、唯一临时文件 + `sync_all` 原子替换、Windows 瞬态锁重试、1000ms 节流自动保存、失败 5000ms 重试与退出 `flush`；`app.rs` 只做生命周期接线。以“上次已保存 JSON”为基线，未变化不写盘，避免首次启动无故生成文件；未知 schema 版本明确拒绝而不是静默覆盖。
4. **无障碍与焦点模型。** `FocusKey` 使用稳定业务身份（路由、业务 ID、静态命名控件），不按渲染下标生成；`FocusRegistry` 让 `FocusHandle` 跨渲染/主题/语言/断点持久。共享控件通过 `AccessibleControl::a11y / a11y_activate` 统一挂 Role、ARIA、本地化名称、Enter/Space 激活与焦点环；焦点环使用 `theme.accent` 1px 边框 + 2px spread 阴影，不覆盖背景色，保证主按钮对比度。
5. **模态与列表焦点。** 模态使用持久 `ModalFocusKey` 与管理器持有的 handles，打开时记录触发焦点，Tab/Shift+Tab 在顶层模态内循环，背景快捷键隔离，关闭/提交后按帧校验归还到仍渲染的触发控件或 `main_focus`。队列关闭统一走 `close_queue`，以 next-frame + epoch 防止陈旧归还；队列/创建歌单候选使用共享 `ListFocusMove` / `list_focus_move_for_key` / `list_focus_target` 做 ArrowUp/ArrowDown/Home/End 导航与 `scroll_to_item`，重复曲目用位置区分 FocusKey。自定义控件的 Enter/Space 激活必须保留 IME、修饰键与 key repeat 守卫。
6. **响应式与主题的收口方向。** 坚持真实重排而非整页缩放；`layout_for_size(width, height)` 在既有宽度断点上增加 `dense_height = height > 0 && height < 720`，用于 960×640 等矮窗收紧垂直间距；`default_lyrics_open(breakpoint)` 只在 Wide 默认展开歌词，Medium 默认收起以恢复 1120 宽度下主内容的多列空间（用户仍可手动打开）。主题新增 `text_tertiary` 供功能性辅助文字使用，`text_faint` 仅保留给装饰/禁用；Editorial Mono 使用独立浅色表面/边框/`soft_shadow()`，`accent_shadow()` 在该主题回退，避免暗色玻璃与蓝光污染浅色主题。
7. **已核实的 GPUI 0.3 约束。** `Div::on_click` 不会自动聚焦，需 `track_focus` 且显式管理 tab stop；GPUI 0.3 / accesskit 当前没有 `aria_disabled`、`aria_invalid`、`aria_hidden`、live-region 便捷 API；全局 `Space` 绑定会抢走聚焦控件的原生激活，因此改为 IME/文本焦点/模态守卫下的原始按键兜底。修改键盘、焦点、ARIA 或滑块前先查本地 GPUI 源码并实测，不要凭旧版记忆写 API。
8. **Windows 标题栏限制。** 保留 GPUI 的 `WindowControlArea::{Drag, Min, Max, Close}` 与 `app_owns_titlebar_drag: true`。已核对 GPUI 0.3 Windows 后端未实现 `start_window_move` / `titlebar_double_click`，`zoom_window()` 是否可靠切换最大化/还原未确认；不要回退到这些 API，除非在当前 Windows 版本重新验证并记录。
9. **视觉与双语文案纪律。** 所有颜色、边框、材质、圆角、阴影、强调色取自 `Theme` 令牌；正文不小于 12px，功能性辅助文字不小于 11px；界面语言 `Locale` 与地区格式 `Region` 相互独立；用户可见文案与无障碍名称全部经 `x-music-i18n` 的 `MessageKey` + `tr`/`trf`，新增或修改时同步中英两份字典并补测试。
10. **多 Agent 协作与验收。** 子 Agent 的“已完成”必须由主 Agent 查看 diff、检查共享文件并在 workspace 根复跑 `cargo check --workspace` / `cargo test --workspace` 后采信；并行任务必须划分互斥文件写集（`app.rs`、`components/mod.rs`、`pages.rs` 等共享文件尤其谨慎）。当前所有 Orca worker 已停止，不要自动恢复。

## 7. 已知问题、错误和风险

- **构建与工程状态**：当前 `cargo check --workspace`、`cargo test --workspace`（96 个测试）通过，`git diff --check` 通过；仍有 dead-code/unused 警告（如 `a11y.rs` 未接入的清理 API、`components/mod.rs` 未删除的旧横向 `playlist_card` 及旧 `action_button`/`page_header`/`section_title`/`track_row`、`covers.rs`/`icons.rs` 部分辅助、`text_input.rs` 部分 ARIA setter、`storage.rs::path`、`theme.rs::rgba_hex` 等）。`cargo fmt --all -- --check` 历史基线失败，本轮未全仓格式化。
- **仍是演示产品，不是可用播放器**：没有真实音频解码/输出、本地文件扫描/导入、音频标签与封面读取、歌词文件解析、真实队列驱动或在线 Provider；播放/进度/音量映射均为模拟数据。`reduce_motion` 与 `crossfade` 只持久化并标注 Coming Soon，没有真实动画降级或音频交叉淡化。
- **没有任何当前代码的 GUI 实机验收**：本轮没有启动 `cargo run -p x-music-app`；四主题 × 双语 × 三断点、字体回退、高 DPI、hover/pressed/disabled、标题栏原生按钮与拖动、Compact 歌词抽屉、叠层/Toast、实际焦点环与滚动均可能存在问题。历史基线 `9fb51d8` 曾在 Windows 启动无 panic，但不能替代当前未提交代码的验收。
- **视觉审查遗留尚未收完**：§4.1 列出的网格阈值、卡片徽章/绝对定位播放键/信息区高度、`track_table` 质量列阈值与 dense 行高、Discover/Playlist 的 640 高收紧、`text_faint` 到 `text_tertiary` 的系统迁移、音质/歌单数量硬编码组合、旧 `playlist_card` 清理仍未完成；Library 缺“所有歌单”集合路由；Toast 无 `ToastKind`/失败重试；禁用态主要靠 opacity；截断文案缺 Tooltip；CJK 回退与等宽/tabular 数字策略未系统化。
- **键盘/IME/读屏仅静态与单测验证**：真实中文 IME 组合/候选/提交/取消、AccessKit 在 Windows 的输出、Tab 顺序、模态焦点陷阱与归还、队列 next-frame 焦点归还、Space 原始兜底优先级、滑块 Home/End/PageUp/PageDown 与拖动捕获均未人工验证。`FocusRegistry` 的 prune/remove 未接入；队列/候选是逐项 tab stop 而非 roving focus，缺 PageUp/PageDown；无曲目时播放条部分缓存控件可能仍可 Tab 到（激活为安全 no-op）；GPUI 0.3 无 live-region API，Toast/搜索计数无法自动播报。
- **持久化未做真实端到端验收**：磁盘布局、跨进程重启恢复、坏 UTF-8/JSON 隔离、权限/只读 ACL、杀毒软件瞬时锁、快速退出 `flush`、异常退出遗留 `.tmp`、多进程竞争均未在 Windows 手测；没有启动期 `.tmp` 清理器；仅支持 schema v1，不迁移旧版本；`app.rs` 退出保存依赖 `on_app_quit` 实际触发。
- **交互/功能缺口**：列表虚拟化、多选、右键菜单、拖放排序、批量操作未实现；无拖拽滚动与完整键盘列表交互；部分空态/错误态、Tooltip、当前播放态与禁用态仍待补齐；`main.rs` 的透明标题栏、`text_input.rs` 的 IME/UTF-16 选区、`app.rs` 的焦点/模态/持久化、播放器滑块属于高风险区，改动后需重点回归。
- **工作区风险**：当前 23 个已修改文件 + 3 个未跟踪源码文件全部未 commit/push；工作区是唯一完整副本。切换机器前若只复制 `git diff` 会漏掉 `a11y.rs`、`storage.rs`、`persistence.rs` 三个新增源码模块。不要把 `target/`、`.serena/`、IDE 配置、日志或临时文件带入提交。

## 8. 下一步（按优先级）

1. **先收尾视觉审查遗留项**（§4.1）：调整 `pages.rs` 歌单网格阈值/卡片徽章/播放键/信息区，`track_table` 质量列阈值与 `dense_height` 行高；让 `discover.rs`、`playlist_page.rs` 消费 `dense_height`；把功能性 `text_faint` 迁移到 `text_tertiary`；清理剩余硬编码组合文案并复用 i18n 键；删除未用旧 `playlist_card`（删除前确认无调用方）；每次改动后保持 `cargo check --workspace` 与 `cargo test --workspace` 通过。
2. **在 Windows 实机启动并做视觉验收**：`cargo run -p x-music-app`，覆盖 960×640、1120×720、≥1360 三档宽度与默认 1120×720，逐一切换四套主题与简体中文/English，检查首页/搜索/歌单/Library/Recent/Favorites/Local/Settings、滚动、hover/pressed/focus/disabled、标题栏原生按钮/拖动、歌词 inline/Compact 抽屉、播放条滑块、模态/Toast/内联新建；截图留档并修复发现的问题。
3. **完成人工键盘、IME 与屏幕阅读器验收**：走通 Tab/Shift+Tab 顺序与模态陷阱/归还、Enter/Space、Esc、Ctrl+Enter、全局快捷键与 IME 守卫、中文 IME 组合/提交/取消、AccessKit 输出；根据实测决定是否接入 `FocusRegistry` prune、改 roving focus、补 PageUp/PageDown 与无曲目禁用策略。
4. **持久化端到端验证与加固**：在 Windows 上验证跨进程恢复设置/歌单/收藏/队列、坏 UTF-8/JSON 隔离、只读权限/锁冲突、退出 `flush`、异常退出 `.tmp` 清理与损坏恢复；明确是否加入启动清理和旧版本迁移策略，保持不静默覆盖不兼容文件。
5. **实现真实 P0 本地播放闭环**：本地文件扫描/导入、标签/封面读取、音频解码与输出、真实播放/暂停/seek/音量、真实队列与缺失文件错误态、Windows 媒体键/托盘；随后再接入合法在线 Provider 与歌词文件解析（含能力降级，不在业务层写死平台）。
6. **工程整理**：在用户同意后再全仓 `cargo fmt` 并分批清理 dead-code/unused 警告，补足对应单测；不要为了变绿删功能或跳过测试。
7. **提交与交接**：仅在用户明确要求时检查 `git status`、staged diff 后 commit/push，确保纳入三个新增源码模块、`Cargo.toml`/`Cargo.lock` 更新，不带 `target/`、`.serena/` 或临时文件。

## 9. 继续工作时需要注意的上下文

- **用户预期**：高审美标准——世界级现代桌面音乐播放器，重视字体、间距、层级、对比度、状态反馈；拒绝模板感和“能编译就算完成”；四套主题均为第一等公民，Editorial Mono 不得照搬暗色玻璃或固定黑阴影；默认 1120×720、最小 960×640，禁止缩放糊弄。
- **环境与仓库**：Windows + PowerShell，Rust 1.100.1 / edition 2024，GPUI 0.3.0 / `gpui_platform` 0.3.0；当前分支 `main` 跟踪 `origin/main`，HEAD `9fb51d8`；工作区未提交。跨机器继续前先确认工作区已完整转移或由用户明确授权提交推送。
- **权威顺序**：用户最新明确指令 > 更深层目录的 `AGENTS.md`（当前无） > 根 `AGENTS.md` > `TASK.md` 快照 > 历史文档/设计稿。恢复会话先读 `AGENTS.md`、`TASK.md`、`git status`/`git diff`，再针对改动范围复跑检查；不要把历史验证当成当前结果。
- **常用数据路径**：`app.state.library.tracks`、`app.state.library.playlists`、`app.state.library.track(id)`；度量类型是 `LayoutMetrics`，统一用 `app.metrics()`；不要写不存在的 `app.state.tracks`/`app.track(id)`，不要另造 `ResponsiveMetrics` 或重复实现 `metrics()`。
- **重点保护**：`main.rs` 透明标题栏与 `WindowControlArea`；`text_input.rs` UTF-16/IME/选区安全；`app.rs` 的单向持久化生命周期、模态焦点陷阱/归还与快捷键守卫；`player_dock.rs` 的 seek/volume 焦点与 `volume_dragging` 独立状态；`components/mod.rs` 的共享 `AccessibleControl` 焦点环与既有公开辅助签名。
- **并行协作**：若再启用 worker，必须给出互斥文件写集；共享文件（`app.rs`、`components/mod.rs`、`pages.rs`、`i18n/src/lib.rs`）一次只允许一个写者；主 Agent 必须审查 diff 并复跑 workspace 验证。当前无运行中的 worker。
- **验证命令（仓库根目录）**：`cargo check --workspace`、`cargo test --workspace --quiet`、`git diff --check`、`cargo fmt --all -- --check`（当前失败，仅记录）、`cargo run -p x-music-app`（尚未执行）。本轮交接实际复跑：check 退出 0、test 96 通过、diff check 退出 0。
- **编辑与纪律**：使用 `apply_patch`；不修无关 bug；不做未要求的大重构；不引入未经说明的新依赖；文档/设计资产不要删；不得用注释测试、空实现或吞异常换取变绿；本轮交接只改文档，未改业务代码；除非用户明确要求，不 commit/push/建分支/开 PR。

## 10. 未验证代码清单（明确标注）

- [ ] **四主题 × 双语 × 三断点真实渲染**：Aurora Glass / Neon Pulse / Vinyl Atelier / Editorial Mono，简体中文 / English，960×640 / 1120×720 / ≥1360；字体回退（Sora + CJK）、高 DPI、长文案截断/溢出/Tooltip、等宽数字、浅色主题阴影与边框、hover/pressed/focus/disabled 均未人工检查。
- [ ] **标题栏与原生窗口**：透明标题栏拖动、最小化/最大化/关闭、禁用前进后退外观、`WindowControlArea` 与 Windows 实际窗口行为未验收。
- [ ] **焦点与键盘链路**：稳定 `FocusKey` 焦点环视觉、Tab/Shift+Tab 顺序、模态陷阱与初始聚焦/归还、`close_queue` next-frame 归还、队列/候选项 Arrow/Home/End + `scroll_to_item`、Enter/Space 激活不冒泡、全局快捷键与 Space 兜底优先级、`FocusRegistry` 清理策略均未实机验证。
- [ ] **IME 与读屏**：真实中文 IME 组合/候选窗/提交/取消、marked_range/选区边界、AccessKit 在 Windows 的角色/名称/状态/选中输出、Toast/搜索计数 live 播报（GPUI 0.3 无便捷 API）均未验证；UTF-8/UTF-16 与字素安全仅有单测。
- [ ] **各页面与弹层交互**：Discover/Search/Playlist/Library/Recent/Favorites/Local/Settings 的筛选、空态、错误态、分页/滚动、Toast、`Add to playlist` 内联新建、创建歌单校验/计数/候选选择/键盘滚动、叠层关闭顺序等未人工走查。
- [ ] **播放条与歌词**：seek/volume 真实鼠标拖动（含移出控件释放、按钮保持）、键盘方向键/Page/Home/End、无曲目禁用策略、音量独立拖动状态、mute/like/shuffle/repeat/queue/lyrics 控件、歌词点击 seek/跟随滚动/翻译/footer 本地化均未实机验证；相关算法有单测但 UI 未启动。
- [ ] **持久化真实磁盘行为**：`%APPDATA%\X-MUSIC\state.json`（及回退路径）加载/保存、1000ms 节流与失败重试、`on_app_quit` flush、跨进程重启恢复、坏 UTF-8/JSON 隔离备份、只读 ACL/锁冲突/杀毒延迟、异常退出 `.tmp`、多进程竞争均未在 Windows 实测；仅有单元测试与模拟锁行为。
- [ ] **视觉审查遗留修复尚未实现**：§4.1 所有 `[ ]` 项（网格/卡片/表格/dense/faint/硬编码拼接/旧组件清理/ToastKind/Tooltip 等）均未完成，不应视为已交付。
- [ ] **非功能性预留**：`reduce_motion`、`crossfade` 等 Coming Soon 设置项仅持久化并显示占位标记；列表虚拟化、多选、右键、拖放、批量操作、在线 Provider、真实音频与本地库均未实现。

## 11. 本次交接复核记录

交接时已核对：分支 `main` / HEAD `9fb51d8`；`git status --short` 为 23 个已修改文件 + 3 个未跟踪源码文件（`a11y.rs`、`storage.rs`、`persistence.rs`）；`cargo check --workspace --quiet` 退出 0；`cargo test --workspace --quiet` 通过 **96** 个测试（`x-music-app` 65、`x-music-core` 21、`x-music-i18n` 10）；`git diff --check` 退出 0。未运行 `cargo run -p x-music-app`，未运行全仓格式化，未做任何 commit/push；本次仅更新 `TASK.md` 与 `AGENTS.md` 文档，未修改业务代码。下一个会话应先以当前工作区为准重新核对 `git status`、`git diff` 与测试基线，再按 §8 的优先级继续。
