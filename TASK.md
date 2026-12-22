# X-MUSIC 开发交接

> 更新时间：2026-12-22（Asia/Shanghai）
>
> 当前状态：**核心 P0 功能、在线 Provider 集成与本轮非人工验收项已实现，尚未人工验收**。`cargo check --workspace` 与 `cargo test --workspace` 全绿（**146 个测试**：app 71、core 26、engine 39、i18n 10），`git diff --check` 通过；`cargo fmt --all -- --check` 历史基线失败。HEAD `db31ffb docs: update handoff baseline after playback integration`，工作区有本轮未提交改动（未跟踪 `system.rs`、`provider.rs`、`provider_gd.rs`）。此前做过启动 smoke 与托盘创建验证（隐藏窗口创建成功、`Shell_NotifyIconW(NIM_ADD)` 返回 1、无 stderr）；本轮在线集成后主要验证为编译/单测/接口响应实测，**未做 GUI/交互/听觉/在线播放/托盘菜单/媒体键人工验收**。

## 1. 当前任务目标

打造 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈固定：Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套第一等主题：**Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono**（浅色）。
- 首发语言：**简体中文 `zh-Hans-CN` + English `en-US`**；界面语言与地区格式独立；用户可见文案走 `x-music-i18n`。
- 核心闭环：搜索、歌单管理、播放控制与队列、同步歌词、音乐库/最近/收藏/本地音乐。
- 窗口：默认约 **1120×720**、最小 **960×640**；按断点真实重排，禁止整页 transform 缩放。
- 本地优先：P0 不依赖网络/账号；在线能力通过合法 Provider 协议接入，不在 UI/业务层写死平台。

## 2. Git 快照与工作区

核对时间：2026-12-22。分支 `main`，跟踪 `origin/main`，HEAD `db31ffb`。

```text
最近提交：
  db31ffb docs: update handoff baseline after playback integration
  009ae24 feat: wire local library scanning and playback into app
  523bcec feat: add engine crate for local library, lyrics and playback
  b1ae44a feat: finish visual review cleanup and dense layouts
  ef62a7c feat: add persistence, accessibility and handoff docs
  9fb51d8 feat: fix app build and polish playback, lyrics and i18n

工作区：有未提交改动（本轮功能补齐、在线 Provider、文档更新；未跟踪 system.rs、provider.rs、provider_gd.rs）
```

除非用户明确要求，不要 commit/push。提交前检查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、临时文件。

## 3. 已完成的工作

### 3.1 产品与设计资产

- `docs/functional-design.md`、`docs/internationalization.md`、`docs/competitive-benchmark.md`、`design/` 概念稿与研究资产均已跟踪。

### 3.2 引擎 crate：`x-music-engine`（提交 `523bcec` + 本轮未提交扩展）

- `library.rs`：本地目录递归扫描、lofty 元数据/内嵌封面/内嵌或同目录歌词读取、按路径稳定 ID、曲库合并/搜索/排序/缺损清理/JSON 存取；九种格式 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf；`scan_roots_controlled` 支持进度回调和协作式取消（`ScanProgress`、`ScanReport.cancelled`）。
- `lyrics.rs`：LRC 解析、时间戳归一化、同步/翻译与纯文本歌词处理。
- `playback/`：symphonia 解码、cpal 真实音频输出、音量/暂停/恢复/停止/seek、队列、顺序/随机/单曲循环/列表循环、上一首/下一首、**PCM 交叉淡入淡出（crossfade）**、后台线程与有界事件通道、`PlayerSnapshot`/`PlayerEvent`。
- `provider.rs`（本轮新增未提交）：在线 Provider 协议与注册表——`MusicProvider` trait、`ProviderCapabilities`、`ProviderRegistry`、`ProviderErrorCode`、`ProviderTrack`/`ProviderSearchRequest`/`ProviderSearchPage`/`ProviderStream`/`ProviderLyrics`、`CancellationToken`；单 provider 失败隔离、能力声明、取消搜索、重复/空 ID 拒绝；新增 `download_url_to_file()`（urllib 直连下载、256MB 上限、180s 超时、`.part` 原子替换、Windows 锁重试）。
- `provider_gd.rs`（本轮新增未提交）：`GdStudioProvider` 直连 GD Studio 聚合 API（默认 `https://music-api.gdstudio.xyz/api.php`，可用 `X_MUSIC_GDSTUDIO_URL` 覆盖；`source=netease`；支持搜索/流地址/歌词/封面，8s 超时、错误码映射、DRM 标记）；只做 HTTP/解析，UI 与缓存留在 app。
- 39 个单测通过，含 provider/registry/GD 解析与本地 mock HTTP 测试、真实 WAV 经输出设备播放到结束的端到端测试（无声卡环境跳过）。

### 3.3 领域层、持久化、无障碍与视觉基线

- `x-music-core`：`Track`/`Playlist`/`PlaybackSession`/`AppState`；`LocalSource`、`Library.local_roots/local_sources/source_path()`、稳定本地曲目 ID、`sync_local_tracks()`、九种 `AudioFormat` 及 `ALL`；演示曲目/歌单可见性方法（`is_demo`、`has_local_sources`、`visible_*` 等）；批量歌单/收藏/队列操作；歌单与曲目重排；纯文本歌词映射；`Settings.provider_preferences` 与 `reduce_motion`/`crossfade_ms` 清洗；26 个单测。
- `persistence.rs`：schema v1 快照、恢复清洗、未知版本拒绝；清洗本地根与来源、provider 偏好、crossfade 上限；保留本地曲目标记；跨进程磁盘实测仍未做。
- `x-music-app/storage.rs`：坏文件隔离、原子替换、Windows 锁重试、节流保存、失败重试、退出 flush；封面缓存目录 `covers/`。
- 无障碍/焦点键盘：稳定 `FocusKey`/`FocusRegistry`、`AccessibleControl`、模态焦点陷阱与归还、队列/候选列表方向键/Home/End + `scroll_to_item`、Space 原始兜底、TextInput UTF-16/IME/选区修复。
- 四主题、`text_tertiary` 对比度单测、响应式 `dense_height`/`default_lyrics_open`、视觉审查清理。

### 3.4 本地库、真实播放与扫描闭环（提交 `009ae24` + 本轮补齐）

- `app.rs`：`PlaybackEngine` 生命周期、后台扫描线程（`std::thread` + `mpsc`）、启动自动扫描 `local_roots`、GPUI 原生 `prompt_for_paths` 多选文件夹、`start_local_scan()`/`cancel_local_scan()`/`rescan_local()`/`poll_scan_results()`、引擎曲目/歌词/封面/格式映射、真实播放/暂停/seek/音量/切歌/随机/循环/自动下一首。
- 扫描进度、取消、失败/缺失文件状态、`AudioError`（引擎初始化失败/设备错误）在 Library/Local 显示横幅并可重试；缺失曲目显示标记与重新扫描入口。
- 演示曲目/歌单与本地曲目共存策略：有本地来源后，演示数据在 Library/Local/歌单/搜索/新建歌单/队列等可见入口隐藏，仅作空库兜底（`visible_*`/可见性方法）；Discover 仍可展示演示精选，具体以实际 UI 为准。
- 封面缓存、ToastKind、`Route::Playlists` 全部歌单页：见 §3.6。

### 3.5 本轮非人工验收功能补齐（未提交）

- **UI/状态细节**：截断标题/曲目名/歌单名 Tooltip；统一禁用态与 hover/pressed/focus；CJK 字体回退栈与等宽/tabular 数字；`reduce_motion` 接入 `cx.set_reduce_motion`；`crossfade` 接入引擎真实淡入淡出；纯文本歌词映射；本地根/来源持久化清洗；扫描进度/取消/重试；音频初始化失败提示。
- **多选与批量操作**：曲目表/队列多选（Ctrl/Shift 与复选框）、全选/清除、批量收藏/取消收藏/加入队列/从队列移除/加入歌单/导入歌单、批量删除自建歌单曲目；模态批量确认。
- **右键菜单**：曲目播放、下一首播放、收藏、加入队列、加入/导入歌单、从歌单/队列移除、跳转歌单；歌单打开/重命名（自建）/删除（自建）/加入队列/收藏全部。
- **拖放排序**：自建歌单曲目顺序拖放（`PlaylistDrag`）与队列顺序拖放，带放置指示与持久化；歌单列表重排/排序支持。
- **虚拟列表**：长曲目/队列/搜索结果按可视范围渲染（`VirtualRange`/`visible_row_range`/滚动偏移），保证大库可用。
- **Provider 架构**：`x-music-engine::provider` 协议与注册表、`Settings.provider_preferences` 持久化、设置页 Provider 卡片（空态/隐私说明/能力标签与启用开关）。
- **Windows 系统集成**：`windows-sys` 托盘图标与菜单（播放/暂停、上一首、下一首、显示、退出）、全局媒体键（Play/Pause、Next、Previous、Stop）、隐藏消息窗口独立线程、`app.rs` 轮询命令与同步文案。
- **其他功能**：ToastKind（成功/错误图标与色调）、全部歌单页 `/playlists` 与侧栏入口、真实封面缓存/显示/歌单拼贴、搜索/页签过滤与可见性统一、本地曲目排序/队列重映射、持久化设置扩展。

### 3.6 后续未提交：真实封面、ToastKind、全部歌单页

- **真实封面显示**：`storage::default_cover_cache_dir()` 缓存到 `covers/`；`app.rs` 的 `local_covers`、`track_cover_path()`、`convert_engine_track()`、`poll_scan_results()`；`save_cover_to_cache()` 校验大小/扩展名/魔数并按 FNV-64 内容哈希命名；`covers::track_cover`/`playlist_collage` 与 `pages::playlist_cover_paths` 接入各界面。
- **ToastKind**：`ToastKind::{Info,Success,Error}`、`notify_toast_kind`/`notify_key_kind`；`overlays.rs` 按类型显示图标与主题色调。
- **全部歌单页**：`Route::Playlists`、`PlaylistsSubtitle`、`render_playlists()`、侧栏“查看全部歌单”。

### 3.7 在线 Provider 集成（本轮未提交，非人工验收项）

- 决策：采用直接 Rust HTTP 对接第三方聚合 API（GD Studio），不嵌入 JS 运行时；统一 `MusicProvider`/Registry 边界，`source=netease`；实测 Windows curl 需 `--ssl-no-revoke`（Rust ureq/rustls 无该问题）；真实接口响应为 search 顶层数组 `{id,name,artist,album}`、url `{url,br}`、pic `{url}`、lyric `{lyric,tlyric}`。
- 引擎：`provider_gd.rs` 实现搜索/流/歌词/封面；`download_url_to_file()` 供在线音频缓存；engine 增加 `ureq`/`serde_json` 依赖。
- 核心：`visible_tracks/is_track_visible` 保留在线曲目（`!track.local`）在本地库存在时可见、隐藏 demo；`search_results` 覆盖可见曲目；持久化由 app 在保存前剔除在线临时曲目并按现有 `from_state` 清理歌单/最近/队列引用（核心 `from_state` 不再误删普通非 local 曲目，修复回归测试）。
- App：注册 GD Provider（已注册 provider 默认开启）；在线搜索 350ms debounce + 取消/序列号防竞态（std::thread + mpsc）；`play_online_result()` 懒插入 `Track(local=false)`（FNV-1a 合成 TrackId、侧表 `OnlineTrackMeta {provider_id,remote_id}`）；320k 流下载到 `storage::default_online_cache_dir()/online-{id}.mp3`、缓存命中复用；播放/暂停/seek/切歌/队列/错误 Toast 适配；后台歌词（LRC + 翻译合并）与封面（按内容哈希缓存）任务；在线曲目封面/歌词/加载状态接入现有 UI 数据源。
- 搜索页：新增在线结果区（Loading/空/失败重试/结果列表，点击或键盘播放、加载/当前播放状态、无障碍与 FocusKey）；仅当启用在线 provider 时显示；**不显示 provider 名称/GD 字样/接口地址/来源标签**。
- 设置页：已移除 Provider 卡片（界面不显示来源/Provider；保留核心 `provider_preferences` 与 API 能力）。
- 验证：`cargo check --workspace`、`cargo test --workspace`（146 通过）、`git diff --check` 通过；GD 真实搜索/url/pic/lyric 接口响应已用 curl 核对。**未人工验证真实应用内搜索/点击播放/下载/歌词/封面/设置与四主题/双语/三断点布局。**

## 4. 尚未完成的工作

### 4.1 人工验收（当前唯一主要缺口，勿误报为已完成）

- **Windows GUI 实机验收**：四主题 × 双语 × 三断点（960×640、1120×720、≥1360）、字体回退、高 DPI、滚动、hover/pressed/focus/disabled、标题栏按钮/拖动、Compact 歌词抽屉、模态/Toast/内联新建、全部歌单页、右键菜单/拖放/虚拟列表现场操作。
- **本地播放验收**：点击 Library/Local 导入按钮、原生文件夹选择器、空目录/大目录/无权限目录/重复目录、扫描进度与取消、扫描完成/失败 Toast；真实 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf 播放/暂停/seek/音量/切歌/随机/循环/自动下一首/crossfade；缺失文件标记与重扫；真实封面在 UI 的显示/裁切/回退/拼贴；歌词高亮/点击 seek/翻译开关/纯文本。
- **系统集成验收**：托盘图标/右键菜单/左键显示/退出；媒体键在真实 Windows 桌面上的响应；开机/焦点切换/多窗口下的行为；注意 Windows 系统媒体控制（SMTC）的元数据/缩略图未实现（可选 P1）。
- **键盘/IME/读屏**：Tab 顺序、模态焦点陷阱与归还、Space 兜底、真实中文 IME 组合/候选/提交/取消、AccessKit 角色/名称/状态/Toast 播报。
- **持久化端到端**：真实 Windows 跨进程重启、退出 flush、坏文件隔离、只读 ACL/锁冲突、异常退出 `.tmp`、`local_roots/local_sources`/`provider_preferences`/歌单顺序/队列恢复。

### 4.2 已知技术限制（非人工验收阻塞）

- **在线 Provider**：已实现 GD Studio 直连并接入搜索/播放/歌词/封面；真实在线播放/封面/歌词渲染、失败重试、弱网/限流、多 Provider 切换、跨地区可用性与版权合规仍待人工验证；`source=netease` 为首期范围，其他平台未接入；应用界面按要求不显示来源/Provider。
- **Windows SMTC/任务栏媒体缩略图**：未实现（托盘与全局媒体键已实现）。
- **演示数据策略**：有本地来源后隐藏演示入口，但 Discover 仍保留演示精选作为空库兜底，可在验收后按产品取舍调整。
- **工程整理**：`cargo fmt --all -- --check` 仍失败；残余 dead-code/unused 警告（约 22 个，含已不再渲染的 `provider_card`/`provider_capability_labels` 与若干历史辅助）；未全仓格式化。

## 5. 修改过的主要文件（本轮重点）

| 路径 | 修改目的 | 状态 |
| --- | --- | --- |
| `crates/x-music-engine/src/library.rs` | 扫描进度/取消（`ScanProgress`、`scan_roots_controlled`） | 35 engine 测试通过 |
| `crates/x-music-engine/src/playback/mod.rs` | crossfade、队列/事件/输出修复 | 35 engine 测试通过 |
| `crates/x-music-engine/src/playback/output.rs` | 输出流/错误/音量/crossfade 支持 | 编译/测试通过 |
| `crates/x-music-engine/src/provider.rs`（新） | Provider 协议/注册表、下载缓存函数 | engine 39 测试通过 |
| `crates/x-music-engine/src/provider_gd.rs`（新） | GD Studio HTTP Provider（搜索/流/歌词/封面） | engine 39 测试通过；真实接口响应 curl 核对；app 未人工验收 |
| `crates/x-music-engine/src/lib.rs` | 导出 `ScanProgress`/`scan_roots_controlled`/provider 类型 | 编译通过 |
| `crates/x-music-core/src/lib.rs` | 可见性、批量操作、重排、纯文本歌词、Settings 扩展 | 26 测试通过 |
| `crates/x-music-core/src/persistence.rs` | provider 偏好/crossfade/root 清洗测试 | 26 测试通过 |
| `crates/x-music-app/src/app.rs` | 扫描进度/取消/重试/音频错误、多选/批量/右键/拖放、Provider 偏好、托盘命令轮询与文案同步、reduce_motion/crossfade 接线 | 编译通过；单测通过；未人工验收 |
| `crates/x-music-app/src/system.rs`（新） | Windows 托盘图标/菜单与全局媒体键 | 编译通过；托盘窗口创建/NIM_ADD 已验证；菜单/热键未人工验证 |
| `crates/x-music-app/src/components/pages.rs` | 曲目表多选/右键/拖放/虚拟范围/缺失/音频/扫描横幅/Provider 相关 UI | 编译通过；未人工验收 |
| `crates/x-music-app/src/components/overlays.rs` | 批量操作栏/上下文菜单/模态批量确认/Toast | 编译通过；未人工验收 |
| `crates/x-music-app/src/components/settings.rs` | reduce_motion 真实开关、crossfade 预设、Provider 卡片 | 编译通过；未人工验收 |
| `crates/x-music-app/src/components/{player_dock,sidebar,search_page,discover,create_playlist,playlist_page,lyrics_panel,mod}.rs` | 可见性/批量/拖放/虚拟列表/Tooltip/状态/歌词映射 | 编译通过；未人工验收 |
| `crates/x-music-app/src/{theme,covers,icons,main,storage}.rs` | CJK/tabular 字体辅助、封面/图标、`mod system`、封面缓存 | 编译通过 |
| `crates/x-music-i18n/src/lib.rs` | 扫描/音频/多选/右键/批量/Provider/系统托盘文案与测试 | 10 测试通过 |
| `crates/x-music-app/Cargo.toml`、`Cargo.lock` | app 引入引擎；Windows 目标引入 `windows-sys 0.61` | 编译通过 |

## 6. 当前实现思路和重要技术决策

1. **核心状态单一事实来源 + 引擎旁路驱动。** 队列、历史、收藏、歌单、持久化留在 `x-music-core`/`XMusicApp`；`PlaybackEngine` 负责真实音频输出与事件。本地曲目通过 `Library.local_sources` 映射 `TrackId`，无源演示曲目走模拟播放兜底。
2. **本地同步按路径稳定 ID。** 扫描线程产出 `(path, Track)`，核心保留用户态字段、清理失效来源并重映射队列；`local_roots/local_sources` 持久化；扫描增加进度回调与取消令牌，UI 只通过 `mpsc` 轮询，不阻塞渲染。
3. **可见性统一在 core。** 演示数据与本地数据共存时，由 `is_demo`/`has_local_sources`/`visible_*` 等纯函数决定可见集合；UI 不各自写死过滤规则（Discover 兜底除外）。
4. **多选/右键/拖放/批量保持单一状态。** 选择集合、上下文菜单、批量模态与拖放状态都在 `app.rs`；组件只传事件到 app 方法；持久化顺序通过 core 方法写回。
5. **Provider 边界。** 引擎定义稳定可选 Provider 协议与注册表；偏好存 core `Settings.provider_preferences`；UI 只基于 `ProviderCapabilities` 展示；不写死某家服务，失败按 provider 隔离。
6. **Windows 系统集成隔离在 `system.rs`。** 独立消息循环线程 + 隐藏消息窗口 + `windows-sys`（仅 Windows 目标依赖）；托盘/热键命令经 channel 到 GPUI 主线程 `tick` 轮询；中英文文案由 app 推送，模块本身不硬编码用户文案；退出时清除托盘图标/注销热键。
7. **持久化严格分层。** core 纯数据清洗，`storage.rs` 负责磁盘原子写/隔离/锁重试/节流，`app.rs` 只接线；不改变 schema v1 兼容策略。
8. **既有无障碍/焦点/响应式/主题纪律沿用。** 稳定 FocusKey、模态陷阱与归还、真实断点重排、四主题令牌化、用户文案全走 i18n。
9. **已核实的 GPUI 限制。** `Div::on_click` 不自动聚焦；无 `aria_disabled`/live-region 便捷 API；Windows 标题栏继续 `WindowControlArea` + `app_owns_titlebar_drag`；不引入未验证的窗口/动画 API。
10. **封面缓存决策。** 不把图片字节写入 `state.json`；app 将引擎 `CoverArt` 写入状态目录同级 `covers/`，FNV-64 内容哈希命名，非法/过大图片忽略并回退主题封面。

## 7. 已知问题、错误和风险

- **构建状态**：`cargo check --workspace`、`cargo test --workspace`（146 通过：app 71、core 26、engine 39、i18n 10）、`git diff --check` 通过；`cargo build -p x-music-app` 成功；`cargo fmt --all -- --check` 失败（历史未格式化）。
- **系统集成验证有限**：已确认 `system.rs` 隐藏窗口创建成功、`Shell_NotifyIconW(NIM_ADD)=1`、启动 5 秒无崩溃/无 stderr；托盘菜单点击、热键注册/响应、退出清理未人工验证；`FindWindowExW(HWND_MESSAGE, ...)` 探测未定位到消息窗口（消息窗口不参与常规查找），但 `CreateWindowExW`/NIM_ADD 已验证。Windows SMTC/任务栏缩略图未实现。
- **在线 Provider**：GD Provider 与 app 搜索/播放/歌词/封面已接通并通过单测；真实播放/下载/封面/歌词显示、失败/限流/无网络提示、在线曲目切歌队列与重启后清理尚未人工验证；第三方接口可用性与版权/合规需后续评估。
- **GUI/交互**：所有新 UI（多选、右键、拖放、虚拟列表、Tooltip、Provider 设置、扫描进度/取消、错误横幅、歌词纯文本）仅编译/单测/smoke，未实机点击或检查四主题/双语/三断点。
- **本地库风险**：应用启动自动重扫大目录可能耗时；扫描线程是否可靠响应取消/退出未实测；封面缓存坏文件/删除/重建跨进程恢复未人工验证；演示数据在 Discover 的兜底展示待验收确认。
- **音频/crossfade**：引擎有测试但 Windows 实际设备切换/独占/无声卡/自动下一首/淡入淡出听感未人工确认；`PlaybackEngine::new()` 失败已显示错误横幅/Toast，但设备恢复重试路径需实机确认。
- **持久化/退出**：`on_app_quit` 顺序 shutdown 引擎/系统托盘/扫描并 flush 持久化；异常退出 `.tmp`、锁冲突、只读 ACL、跨进程重启仍未实测。
- **工作区风险**：本轮全部改动未提交；提交前检查 staged 内容，勿带 `target/`、`.serena/`、日志/临时文件；除非用户明确要求不 commit/push。

## 8. 下一步（按优先级）

1. **Windows 实机验收**：四主题 × 双语 × 三断点、字体回退、高 DPI、标题栏、Tooltip、禁用/焦点状态、全页面滚动与长文案；修复问题。
2. **本地库/真实播放人工走查**：文件夹选择、扫描进度/取消/重试、缺失文件、封面显示、歌词同步/翻译/纯文本、九种格式播放、seek/音量/切歌/随机/循环/自动下一首/crossfade、错误 Toast/音频错误横幅。
3. **系统集成人工验证**：托盘菜单/左键/右单击/退出清理、全局媒体键、多窗口焦点、启动/退出无残留图标；按需要决定是否补 SMTC/任务栏缩略图。
4. **持久化真实磁盘验证**：跨进程重启恢复 `local_roots/local_sources`、liked/歌单引用与顺序/队列/设置/provider 偏好；坏文件隔离、ACL/锁、异常 `.tmp`。
5. **键盘/IME/读屏验证**：Tab、模态陷阱/归还、Enter/Space、全局快捷键、中文 IME、AccessKit。
6. **在线功能人工验收**：真实应用内搜索（中英文/长查询/无结果/断网/限流）、点击在线结果播放/暂停/seek/切歌/下载缓存、歌词与封面显示、错误 Toast/重试、重启不在库中残留在线临时曲目；确认界面不出现 Provider 名称/接口地址/Provider 卡片。
7. **后续功能与整理**：按需扩展多 Provider/更多 source、修复在线队列与本地库边界；按产品取舍调整 Discover 演示兜底；`cargo fmt` 全仓整理仅在用户同意后做。
8. **提交与交接**：只有用户明确要求时，检查 staged diff 后 commit/push。

## 9. 继续工作时需要注意的上下文

- **用户预期**：高审美标准、世界级现代桌面音乐播放器；拒绝模板感与“能编译就算完成”；四主题第一等公民，Editorial Mono 不得照搬暗色玻璃；默认 1120×720、最小 960×640，禁止缩放糊弄。
- **环境与仓库**：Windows + PowerShell，Rust 1.100.1 / edition 2024，GPUI 0.3.0；分支 `main` 跟踪 `origin/main`，HEAD `db31ffb`；工作区有本轮未提交改动（见 `git status`）；未跟踪文件 `crates/x-music-app/src/system.rs`、`crates/x-music-engine/src/provider.rs`、`crates/x-music-engine/src/provider_gd.rs` 必须纳入版本控制视野。
- **权威顺序**：用户最新指令 > 更深层目录 `AGENTS.md`（当前无）> 根 `AGENTS.md` > `TASK.md` 快照 > 历史文档/设计稿。
- **常用数据路径**：`app.state.library.tracks`、`app.state.library.playlists`、`app.state.library.track(id)`、`app.state.library.local_sources`、`app.state.library.local_roots`、`app.state.library.settings.provider_preferences`；度量类型 `LayoutMetrics`，统一用 `app.metrics()`；不要写不存在的 `app.state.tracks`/`app.track(id)`。
- **重点保护**：`main.rs` 透明标题栏与 `WindowControlArea`；`text_input.rs` UTF-16/IME/选区安全；`app.rs` 引擎/扫描线程/托盘/持久化/模态焦点/快捷键守卫；`player_dock.rs` seek/volume 焦点与 `volume_dragging`；`components/mod.rs` 的 `AccessibleControl` 与共享辅助签名；`system.rs` 的 Win32 清理顺序。
- **并行协作**：若启用 worker，必须给出互斥文件写集；共享文件（`app.rs`、`components/mod.rs`、`pages.rs`、`i18n/src/lib.rs`）一次只允许一个写者；主 Agent 必须审查 diff 并复跑 workspace 验证。当前无运行中的 worker。
- **验证命令**：`cargo check --workspace`、`cargo test --workspace --quiet`、`git diff --check`、`cargo fmt --all -- --check`（当前失败，仅记录）、`cargo run -p x-music-app`（尚未人工操作）。
- **编辑与纪律**：使用 `apply_patch`；不修无关 bug；不做未要求的大重构；不引入未经说明的新依赖（`windows-sys` 已说明并仅限 Windows 目标）；文档/设计资产不要删；不得用注释测试、空实现或吞异常换取变绿；除非用户明确要求，不 commit/push/建分支/开 PR。

## 10. 未验证代码清单（明确标注）

- [ ] **Windows GUI 实机验收**：四主题 × 简体中文/English × 960×640 / 1120×720 / ≥1360、CJK 回退与 tabular 数字、高 DPI、长文案换行/截断/Tooltip、四主题 hover/pressed/focus/disabled/阴影、标题栏拖动/最小化/最大化/关闭、Compact 歌词抽屉。
- [ ] **本地文件夹扫描**：Library/Local 导入按钮、原生文件夹选择器、空目录/大目录/无权限/重复目录、扫描进度/取消/重试、扫描完成/失败/选择失败 Toast、缺失曲目标记。
- [ ] **真实音频**：应用内播放 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf；暂停/恢复/seek/音量/上一首/下一首/随机/循环/自动下一首；crossfade 切换听感；音频错误横幅/设备不可用提示与重试。
- [ ] **封面/歌词**：真实内嵌封面缓存、显示、裁切、回退与歌单拼贴；同步/翻译/纯文本歌词高亮、点击 seek、翻译开关。
- [ ] **多选/右键/拖放/虚拟列表**：Ctrl/Shift 与复选框多选、全选/清除、批量收藏/队列/歌单/导入/移除、上下文菜单各动作、自建歌单曲目拖放与队列拖放、长列表滚动与可视范围渲染。
- [ ] **在线功能（GD Studio）**：应用内在线搜索、点击结果播放/暂停/seek/切歌、320k 下载缓存与重试、歌词/翻译与封面显示、错误/断网/限流提示；确认界面不显示 Provider 名称/Provider 卡片/接口地址；`provider_preferences` 持久化与重启恢复（UI 已隐藏来源设置）。
- [ ] **普通非 local 曲目持久化回归**：core 单测已覆盖；app 保存时剔除在线临时曲目与引用清理需跨进程验证。
- [ ] **Windows 系统集成**：托盘图标可见性/右键菜单/左键显示/退出、托盘文案随语言/播放状态更新、全局媒体键响应、退出后图标与热键清理；SMTC/任务栏缩略图未实现。
- [ ] **键盘/IME/读屏**：Tab/Shift+Tab、模态陷阱/归还、队列/候选方向键/Home/End、Enter/Space、全局快捷键与 Space 兜底优先级、真实中文 IME、AccessKit 输出与 Toast 播报。
- [ ] **持久化真实磁盘行为**：`state.json` 加载/保存、节流与失败重试、`on_app_quit` flush、跨进程重启恢复 `local_roots/local_sources`/liked/歌单顺序/队列/设置/provider 偏好、坏文件隔离、只读 ACL/锁冲突、异常退出 `.tmp`。
- [ ] **工程整理**：`cargo fmt --all -- --check` 仍失败；残余 dead-code/unused 警告；未全仓格式化。

## 11. 本次复核记录

复核时间 2026-12-22：分支 `main` / HEAD `db31ffb`（另有本轮未提交改动 + 未跟踪 `system.rs`、`provider.rs`、`provider_gd.rs`）；`cargo test --workspace` 通过 **146** 个测试（app 71、core 26、engine 39、i18n 10）；`cargo check --workspace` 退出 0（既有 dead-code/unused 警告）；`cargo build -p x-music-app` 成功；GD 真实接口 search/url/pic/lyric 响应已 curl 核对；早前启动 smoke 5 秒未退出、stderr 为空，托盘隐藏窗口创建成功且 `Shell_NotifyIconW(NIM_ADD)=1`；`git diff --check` 通过；未做 GUI/交互/听音/在线播放/托盘菜单/媒体键人工验收、未全仓格式化。下一个会话先核对 `git status` / `git diff` 与本记录，再从 §8 优先级继续。
