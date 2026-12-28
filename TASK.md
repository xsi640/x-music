# X-MUSIC 开发交接

> 更新时间：2026-12-28（Asia/Shanghai）
>
> 当前状态：**已完成 `TASK.md` §4.3 的 7 项界面与交互修改、多格式音频真实集成测试（10 项）与扫描层元数据修复，并已提交推送于 `11ae64c`；后续虚拟列表滚动修复与统一主题化垂直滚动条已提交推送于 `e6c5425`；之后将“播放队列”统一改名为“播放列表”、加宽滚动条命中区并改进拖动；最新已将本地音乐重新选择文件夹改为“替换根目录后重扫”，`rescan` 则重扫当前根目录。上述最新改动尚未提交**。`cargo check --workspace`、`cargo test --workspace --quiet` 全绿（**193 个测试**：app 82、core 44、engine 57、i18n 10），`git diff --check` 通过；`cargo fmt --all -- --check` 历史基线失败。已在本机通过 UIA/Win32 验证：960×640/1120×720 启动、新建歌单封面精简与宽屏预览、合并播放模式循环、本地与队列双击播放、最近页延迟刷新、在线搜索右下角进度卡；修复后已验证音乐库/本地音乐滚动到中段与末尾时虚拟列表持续更新、可见行完整；主内容/队列/新建歌单候选滚动条已实测出现，主内容及播放列表滚动条轨道点击与滑块拖动可改变列表位置，播放列表标题/工具提示/关闭按钮已显示为“播放列表/关闭播放列表”。**完整四主题×双语×三断点视觉、真实听音、CUE 区间应用内播放、在线缓存跨进程重启、托盘菜单/媒体键、IME/读屏与全多格式应用内人工验收仍未完成。**

## 1. 当前任务目标

打造 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈固定：Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套第一等主题：**Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono**（浅色）。
- 首发语言：**简体中文 `zh-Hans-CN` + English `en-US`**；界面语言与地区格式独立；用户可见文案走 `x-music-i18n`。
- 核心闭环：搜索、歌单管理、播放控制与队列、同步歌词、音乐库/最近/收藏/本地音乐。
- 窗口：默认约 **1120×720**、最小 **960×640**；按断点真实重排，禁止整页 transform 缩放。
- 本地优先：P0 不依赖网络/账号；在线能力通过合法 Provider 协议接入，不在 UI/业务层写死平台。

## 2. Git 快照与工作区

核对时间：2026-12-28。分支 `main`，跟踪 `origin/main`，最近代码提交见下方（`e6c5425`，前序 `11ae64c`、`fa19839`）。

```text
最近提交：
  e6c5425 fix: repair virtual track scrolling and add themed scrollbars
  11ae64c feat: refine playback interactions and validate multi-format audio
  8dcfe93 docs: record multi-format commit state in handoff
  df248c1 docs: update handoff for multi-format audio support
  fa19839 feat: add Opus, WavPack, Musepack and Matroska audio support
  f84442d feat: complete playback reliability and community sources
  6601b5e feat: complete feature pass and add online provider
  db31ffb docs: update handoff baseline after playback integration
  009ae24 feat: wire local library scanning and playback into app
  523bcec feat: add engine crate for local library, lyrics and playback
  b1ae44a feat: finish visual review cleanup and dense layouts
  ef62a7c feat: add persistence, accessibility and handoff docs

工作区：代码提交 `e6c5425` 已推送至 `origin/main`，当前有未提交的播放列表文案/滚动条改进与本地根目录替换逻辑；前序 `11ae64c`（七项交互/多格式集成测试/扫描修复），历史可用性修复 + CUE/缓存/设置开关在 f84442d，多格式第一轮在 fa19839
```

除非用户明确要求，不要 commit/push。提交前检查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、临时文件。

## 3. 已完成的工作

### 3.1 产品与设计资产

- `docs/functional-design.md`、`docs/internationalization.md`、`docs/competitive-benchmark.md`、`design/` 概念稿与研究资产均已跟踪。

### 3.2 引擎 crate：`x-music-engine`（提交 `523bcec` + `f84442d`）

- `library.rs`：本地目录递归扫描、lofty 元数据/内嵌封面/内嵌或同目录歌词读取、按路径稳定 ID、曲库合并/搜索/排序/缺损清理/JSON 存取；十种格式 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf/Ape；同目录 `.cue` 展开为独立区间曲目；`scan_roots_controlled` 支持进度回调和协作式取消（`ScanProgress`、`ScanReport.cancelled`）。
- `lyrics.rs`：LRC 解析、时间戳归一化、同步/翻译与纯文本歌词处理。
- `playback/`：symphonia 解码、cpal 真实音频输出、音量/暂停/恢复/停止/seek、队列、顺序/随机/单曲循环/列表循环、上一首/下一首、**PCM 交叉淡入淡出（crossfade）**、后台线程与有界事件通道、`PlayerSnapshot`/`PlayerEvent`。
- `provider.rs`（已提交于 `f84442d`）：在线 Provider 协议与注册表——`MusicProvider` trait、`ProviderCapabilities`、`ProviderRegistry`、`ProviderErrorCode`、`ProviderTrack`/`ProviderSearchRequest`/`ProviderSearchPage`/`ProviderStream`/`ProviderLyrics`、`CancellationToken`；单 provider 失败隔离、能力声明、取消搜索、重复/空 ID 拒绝；新增 `download_url_to_file()`（urllib 直连下载、256MB 上限、180s 超时、`.part` 原子替换、Windows 锁重试）。
- `provider_community.rs`（已提交于 `f84442d`）：社区多源 Provider，搜索并行查询网易/QQ/酷狗/酷我，取流使用社区维护的线路池（网易 bileizhen/qjqq/官方，QQ vkeys/yuafeng/cyapi，酷我 nmobi/mobi/anti/海棠，酷狗 kxwa/cyapi/官方），带健康度降权、连续失败冷却和自动降级；歌词/封面优先平台接口，酷我歌词/封面用网易或 QQ 同名匹配兜底；`provider_gd.rs` 已移除。
- 47 个单测通过，含 provider 协议/注册表、社区四平台解析与 URL 提取、CUE 展开/编码/时间戳、APE PCM 转换、真实 WAV 经输出设备播放到结束与 CUE 区间裁剪测试（无声卡环境跳过）。

### 3.3 领域层、持久化、无障碍与视觉基线

- `x-music-core`：`Track`/`Playlist`/`PlaybackSession`/`AppState`；`LocalSource`、`Library.local_roots/local_sources/source_path()`、稳定本地曲目 ID、`sync_local_tracks()`、九种 `AudioFormat` 及 `ALL`；无源本地行过滤与在线曲目可见性（`visible_*` 等）；随机/循环队列；批量歌单/收藏/队列操作；歌单与曲目重排；纯文本歌词映射；`Settings.provider_preferences` 与 `reduce_motion`/`crossfade_ms` 清洗；35 个单测。**已彻底移除演示曲目/演示歌单/模拟播放兜底。**
- `persistence.rs`：schema v1 快照、恢复清洗、未知版本拒绝；清洗本地根与来源、provider 偏好、crossfade 上限；自动移除历史遗留的演示曲目、演示歌单和无来源本地行；跨进程磁盘实测仍未做。
- `x-music-app/storage.rs`：首次启动/坏文件回退为空库（`AppState::default()`）；坏文件隔离、原子替换、Windows 锁重试、节流保存、失败重试、退出 flush；保留原始加载基线以便自动保存清洗迁移；封面缓存目录 `covers/`。
- 无障碍/焦点键盘：稳定 `FocusKey`/`FocusRegistry`、`AccessibleControl`、模态焦点陷阱与归还、队列/候选列表方向键/Home/End + `scroll_to_item`、Space 原始兜底、TextInput UTF-16/IME/选区修复。
- 四主题、`text_tertiary` 对比度单测、响应式 `dense_height`/`default_lyrics_open`、视觉审查清理。

### 3.4 本地库、真实播放与扫描闭环（提交 `009ae24` + 本轮补齐）

- `app.rs`：`PlaybackEngine` 生命周期、后台扫描线程（`std::thread` + `mpsc`）、启动自动扫描 `local_roots`、GPUI 原生 `prompt_for_paths` 多选文件夹、`start_local_scan()`/`cancel_local_scan()`/`rescan_local()`/`poll_scan_results()`、引擎曲目/歌词/封面/格式映射、真实播放/暂停/seek/音量/切歌/随机/循环/自动下一首。
- 扫描进度、取消、失败/缺失文件状态、`AudioError`（引擎初始化失败/设备错误）在 Library/Local 显示横幅并可重试；缺失曲目显示标记与重新扫描入口。
- 无演示数据策略：生产代码不再包含演示曲目/歌单/模拟播放。空库时 Discover 显示导入本地音乐/在线搜索入门卡片，Library/Local 显示真实空态与导入入口；历史 `state.json` 里的演示曲目与 6 个演示歌单在加载清洗时自动移除。仅在有真实本地来源或在线来源时才能进入播放。
- 封面缓存、ToastKind、`Route::Playlists` 全部歌单页：见 §3.6。

### 3.5 非人工验收功能补齐（已提交于 f84442d）

- **UI/状态细节**：截断标题/曲目名/歌单名 Tooltip；统一禁用态与 hover/pressed/focus；CJK 字体回退栈与等宽/tabular 数字；`reduce_motion` 接入 `cx.set_reduce_motion`；`crossfade` 接入引擎真实淡入淡出；纯文本歌词映射；本地根/来源持久化清洗；扫描进度/取消/重试；音频初始化失败提示。
- **多选与批量操作**：曲目表/队列多选（Ctrl/Shift 与复选框）、全选/清除、批量收藏/取消收藏/加入队列/从队列移除/加入歌单/导入歌单、批量删除自建歌单曲目；模态批量确认。
- **右键菜单**：曲目播放、下一首播放、收藏、加入队列、加入/导入歌单、从歌单/队列移除、跳转歌单；歌单打开/重命名（自建）/删除（自建）/加入队列/收藏全部。
- **拖放排序**：自建歌单曲目顺序拖放（`PlaylistDrag`）与队列顺序拖放，带放置指示与持久化；歌单列表重排/排序支持。
- **虚拟列表**：长曲目/队列/搜索结果按可视范围渲染（`VirtualRange`/`visible_row_range`/滚动偏移），保证大库可用。
- **Provider 架构**：`x-music-engine::provider` 协议与注册表、`Settings.provider_preferences` 持久化、设置页 Provider 卡片（空态/隐私说明/能力标签与启用开关）。
- **Windows 系统集成**：`windows-sys` 托盘图标与菜单（播放/暂停、上一首、下一首、显示、退出）、全局媒体键（Play/Pause、Next、Previous、Stop）、隐藏消息窗口独立线程、`app.rs` 轮询命令与同步文案。
- **其他功能**：ToastKind（成功/错误图标与色调）、全部歌单页 `/playlists` 与侧栏入口、真实封面缓存/显示/歌单拼贴、搜索/页签过滤与可见性统一、本地曲目排序/队列重映射、持久化设置扩展。

### 3.6 真实封面、ToastKind、全部歌单页（已提交于 f84442d）

- **真实封面显示**：`storage::default_cover_cache_dir()` 缓存到 `covers/`；`app.rs` 的 `local_covers`、`track_cover_path()`、`convert_engine_track()`、`poll_scan_results()`；`save_cover_to_cache()` 校验大小/扩展名/魔数并按 FNV-64 内容哈希命名；`covers::track_cover`/`playlist_collage` 与 `pages::playlist_cover_paths` 接入各界面。
- **ToastKind**：`ToastKind::{Info,Success,Error}`、`notify_toast_kind`/`notify_key_kind`；`overlays.rs` 按类型显示图标与主题色调。
- **全部歌单页**：`Route::Playlists`、`PlaylistsSubtitle`、`render_playlists()`、侧栏“查看全部歌单”。

### 3.7 在线 Provider 集成（已提交于 f84442d，非人工验收项）

- 决策：改用社区多源 Provider，不依赖 GD Studio，不嵌入 JS 运行时；搜索走平台公开网页接口，取流走社区线路池，统一 `MusicProvider`/Registry 边界；实测 Windows curl 需 `--ssl-no-revoke`（Rust ureq/rustls 无该问题）。
- 引擎：`provider_community.rs` 实现四平台搜索、社区线路取流、歌词与封面；`download_url_to_file()` 供在线音频缓存；engine 增加 `ureq`/`serde_json` 依赖。
- 核心：`visible_tracks/is_track_visible` 只保留有本地来源的本地曲目与在线曲目（`!track.local`），无来源本地行不可见；`search_results` 覆盖可见曲目；持久化由 app 在保存前剔除在线临时曲目并按现有 `from_state` 清理歌单/最近/队列引用。
- App：注册 CommunityProvider（已注册 provider 默认开启）；在线搜索 350ms debounce + 取消/序列号防竞态（std::thread + mpsc）；`play_online_result()` 懒插入 `Track(local=false)`（FNV-1a 合成 TrackId、侧表 `OnlineTrackMeta {provider_id,remote_id,info}`）；按流 URL/音质识别 mp3/flac/m4a 扩展名下载后转为带 `LocalSource.cached=true` 的持久化本地曲目（稳定 64 位缓存路径，兼容旧 `online-{trackid:08x}.mp3` 回退），重启/重扫保留，封面 `cover_path` 随来源持久化，命中缓存时不再调用 Provider 取流；播放/暂停/seek/切歌/队列/错误 Toast 适配；后台歌词（LRC + 翻译合并）与封面（按内容哈希缓存）任务；在线曲目封面/歌词/加载状态接入现有 UI 数据源。
- 搜索页：新增在线结果区（Loading/空/失败重试/结果列表，点击或键盘播放、加载/当前播放状态、无障碍与 FocusKey）；仅当启用在线 provider 时显示；**不显示 provider 名称/接口地址/来源标签**。
- 设置页：已移除 Provider 卡片（界面不显示来源/Provider；保留核心 `provider_preferences` 与 API 能力）。
- 验证：`cargo check --workspace`、`cargo test --workspace`（当前 172 通过）、`git diff --check` 通过；临时引擎探针已实测网易/QQ/酷狗/酷我四平台搜索、320k 取流、歌词、封面与完整音频下载（含 ID3/fLaC 头校验）。**CUA 激活窗口失败，未人工验证应用内搜索/点击播放/缓存重启/设置与四主题/双语/三断点布局。**

### 3.8 2026-12-25 可用性根因修复（已提交于 f84442d）

- **扫描保护**：`sync_local_tracks_preserving()` 对扫描失败范围（离线盘/无权限目录/不可读文件）保留旧本地曲目、收藏与歌单成员，不再因部分失败误删数据；导入本地音乐后同步清理队列中不可见曲目与失效上下文。
- **播放队列与索引**：核心队列真正支持随机播放与历史回退，单曲循环下手动“下一首/上一首”会切歌；无来源本地行不再导致歌单点击/拖放/队列激活索引错位；持久化快照过滤无效队列项时同步重映射 `queue_index`。
- **音频引擎**：crossfade 淡入改为跨回调绝对位置计算，消除每个音频回调重置造成的锯齿；音频流错误后丢弃失效 cpal stream，重试时重建；停止态 seek 后恢复保留目标位置；5.1/多声道降混不再丢弃中置/环绕声道。
- **数据安全**：读取失败和未知 schema 版本进入只读模式，不自动保存、不隔离删除原文件；正常关窗由 `Drop for XMusicApp` 执行 flush；首次启动/坏文件恢复为空库并保持暂停；读取成功后自动保存旧演示数据的清洗迁移。
- **彻底移除演示数据**：删除 `AppState::demo`、`Library::demo`、`demo_tracks` 与模拟播放兜底；无效/无来源曲目不再可播放；清理 `CommonDemoMode`/`ToastDemoNotice` 文案并新增空曲库与无来源提示；发现页空库显示真实入门引导。
- **任务栏/托盘图标**：新增多尺寸 `assets/x-music.ico`、`assets/x-music.rc` 与 `build.rs`（`embed-resource` 编译 ID 1 图标资源），GPUI Windows 启动时自动加载为窗口类大小图标，托盘改用同一图标；已核对 exe 图标资源可提取且运行窗口 `GCLP_HICON`/`GCLP_HICONSM` 非空。
- **歌词与 i18n**：LRC 极大时间戳/offset 使用溢出安全计算；翻译合并每行最多消费一次；补齐英文单周复数与只读版本提示；移除无歌词/在线/纯文本场景的“Embedded LRC / Demo data”误导文案与缺失音质占位。
- **界面反馈**：Toast 在多选工具栏出现时自动上移避免拦截批量操作；侧栏歌单拼贴改用真实封面数量布局，不再伪造四张封面；无当前曲目时播放控制禁用视觉与交互；右键菜单纳入 Esc 关闭和全局快捷键守卫。
- **启动崩溃修复**：扫描期间页头与扫描横幅不再同时渲染相同 ID 的取消按钮，消除 GPUI 调试模式 `Duplicate a11y node id` panic；新二进制已实际启动并保持窗口运行。
- **回归测试**：新增扫描保护、随机队列/手动切歌、无源本地行过滤、旧演示数据迁移、队列清理、持久化索引、crossfade 跨回调、LRC 溢出、翻译去重、多声道降混、只读状态与英文复数测试。

### 3.9 2026-12-25 最新：CUE/APE、主题静默切换、在线缓存持久化（已提交于 f84442d）

- **CUE/APE**：`AudioFormat::Ape`；`library.rs` 识别 `.ape` 并展开同目录 `.cue`（UTF-8/BOM/GB18030/UTF-16、多 `FILE`、每首曲目时长与元数据）；`Track.source_start_ms` 与 `LocalSource.start_ms` 按 `(path, start_ms)` 生成稳定独立 ID；`playback` 新增 `play_path_range`/`PlaybackEngine::play_path_range` 按区间解码与 seek/pause/resume/结束。`ape-decoder 0.3.2` 已 vendored 到 `vendor/ape-decoder` 并通过 `[patch.crates-io]` 修补旧版 3.95–3.98（version < 3990）熵解码表与分支；dev 构建为该 crate 设 `opt-level = 2`。实测 `E:\music\alan` 1 个 APE + 1 个 CUE 展开 14 首，`E:\music` 扫描 297 首；真实 `CDImage.ape` 在 release 探针中验证 331653ms 起点区间播放（5 秒推进至 4880ms 且无错误）与 500ms 区间正常 `TrackEnded`。
- **主题静默切换**：`XMusicApp::set_theme()` 不再弹出 `ToastThemeChanged`，仅更新主题/设置/输入样式并重绘，避免切换风格时显示 Toast 倒计时进度。
- **在线缓存**：`storage::online_cache_path()` 以 provider+remote 稳定哈希命名，下载完成后 `promote_online_track_to_cache()` 将临时在线曲目升级为本地来源（`cached=true`、provider/remote、cover_path），`sync_local_tracks_preserving()` 始终保留缓存来源；旧缓存文件可回退复用；`track_cover_path()` 支持来源 cover_path 回退。缓存命名/旧命名、核心保留逻辑与持久化清洗均有单测。
- **最近播放点击不排序**：`AppState::record_recent()` 当前处于 `Route::Recent` 时直接返回，不把点击曲目移到最前；行点击播放、暂停恢复、上一首/下一首/自动切歌均保持当前最近列表顺序。离开最近页后的播放仍按原规则更新最近顺序；新增核心回归测试。
- **设置按钮开关**：`AppState::toggle_settings()` 在非设置页进入设置、在设置页返回上一页（无历史时回 Discover）；标题栏、侧栏（宽/紧凑）与 `OpenSettings` 快捷键统一调用 `XMusicApp::toggle_settings()`；新增核心回归测试。
- **语言切换入口**：移除主界面标题栏的 `title-locale` 按钮与 `cycle_locale()`，语言切换仅保留在设置页的界面语言选择区。
- **验证**：`cargo check --workspace`、`cargo test --workspace`（172 通过：app 73、core 42、engine 47、i18n 10）、`git diff --check` 通过；`cargo build -p x-music-app` 成功；新二进制实际启动；社区 Provider 引擎探针实测四平台搜索/取流/歌词/封面/下载通过；CUA 尝试激活当前窗口做应用内搜索失败，**未完成应用内 CUE 区间点击播放、在线下载后重启离线复用与完整 GUI 验收**。

### 3.10 2026-12-25 多格式音频支持（已提交于 fa19839，未真实验收）

- **当前任务目标**：响应“添加更多流行的音频格式”，本轮确认范围为首批纯 Rust 方案：**Opus（`.opus`，含 Ogg Opus、CAF/MP4/MKA 内 Opus）、WavPack（`.wv`、`.wvc`）、Musepack（`.mpc`/`.mp+`/`.mpp`，SV7/SV8）、Matroska 音频（`.mka`/`.mkv`/`.webm`，只取音轨）、MP1/MP2（`.mp1`/`.mp2`）**；DSF/DFF（DSD）与 WMA 明确留待后续阶段，不在本轮代码中伪装支持。
- **已完成代码**：
  - 依赖：`crates/x-music-engine/Cargo.toml` 将 `symphonia` 从 0.5.4 升级到 `0.6.1`（`all`），新增 `symphonia-opus = "0.1.3"`、`oxideav-wavpack = "0.0.6"`、`oxideav-musepack = "0.0.5"`，dev-dependency 新增 `opus-pure = "0.2.7"` 供后续测试生成 Opus；`Cargo.lock` 已同步更新（移除 `symphonia-utils-xiph`，新增 `symphonia-common` 及 OxideAV/Opus 依赖）。
  - 模型与映射：`x-music-engine::library::MediaFormat` 与 `x-music-core::AudioFormat` 扩展为 16 种格式，新增 `Mp1/Mp2/Opus/WavPack/Musepack/Matroska`；`from_extension/from_path/as_str` 与 `AudioFormat::ALL/label` 同步；`library.rs` 的扩展名映射单测已更新为 `opus/OPUS/wv/mpc/mp+/mka/mkv/WebM/mp1/mp2`，不再断言 `opus => None`。
  - Symphonia 0.6 探测层：新增 `crates/x-music-engine/src/media_probe.rs`，封装 `Probe`、默认 codec 注册表（额外以 `Tier::Fallback` 注册 `symphonia_opus::OpusDecoder`）、轨道信息（采样率/声道/时长/`time_base`/`delay`）与 `AudioDecoderOptions::gapless(false)`（改由解码层统一手动 trim，支持 packet trim 与 Opus `OpusHead` pre-skip 回退）。
  - 扫描与元数据：`library.rs` 对 Matroska 走 `inspect_matroska_file()`，用 Symphonia 元数据读取标题/艺术家/专辑/专辑艺术家/流派/年份/曲目号/碟号/歌词/内嵌封面（`FrontCover` 优先、否则首张；同时合并当前音频轨的 per-track 标签/封面，并保留同目录 LRC 优先与文件名回退）；APE 与 Matroska 之外的格式继续走 lofty（lofty 已支持 `.opus`、`.wv`、`.mpc`）。
  - 解码分派：`playback/decoder.rs` 新增 `decode_wavpack_into_shared()`（`oxideav_wavpack::StreamReader` + 可选同名 `.wvc`；整数/浮点 PCM 缩放；DSD-in-WV 明确报错）、`decode_musepack_into_shared()`（`oxideav_musepack::mpc_decode::decode_mpc_stream_tagged`，整文件解码后按起止帧切片/重采样）与 `decode_symphonia_into_shared()`（Symphonia 0.6 通用音频缓冲按帧复制为 `f32`，手动 `trim_start/trim_end` 与 Opus `pre_skip`；对无显式 `time_base` 的 Ogg/MP3 回退为 `1/source_rate`，seek 使用同一时间基计算补偿帧）。`probe_audio_info()` 优先 lofty，WavPack 在 lofty 失败时回退到 OxideAV 头扫描，Symphonia 时长回退使用 `track.num_frames`；APE 路径保持原有独立实现。
  - 应用接线：`app.rs` 更新 `convert_engine_format`、`audio_extension_from_url`、`format_for_audio_path`（新增 `opus/wv/mpc/mp+/mpp/mka/mkv/webm/mp1/mp2/oga`）；`provider_community.rs` 的 `stream_quality_for_url` 将 `.opus` 与 `.ogg/.oga` 区分；`storage.rs` 在线缓存查找扩展名列表扩充为 `mp3/flac/m4a/aac/ogg/opus/wav/wv/mpc/mka/mp1/mp2`。
- **首轮未验证项及后续进展**：首轮提交时未有任何真实音频集成测试或人工听音；2026-12-28 已新增 10 项真实多格式集成测试并修复扫描层缺口（见 §3.11）。仍未完成：人工听音验收、WavPack DSD 拒绝样本、Musepack 长文件内存压力、Symphonia 0.6 升级后旧格式应用内真实播放回归、Local 页 16 格式徽章三断点目视验收；DSF/DFF 与 WMA 尚未实现。
- **本轮验证记录**：提交前运行 `cargo check --workspace` 退出 0（仅既有 dead-code/unused 警告）；`cargo test --workspace --quiet` 通过 **172** 个测试（app 73、core 42、engine 47、i18n 10）；`git diff --check` 通过；代码已提交并通过 `git push` 推送（`fa19839`）。编辑过程中曾关闭两个并行子任务（测试编写与只读审查），关闭时均未修改工作区文件，未采信任何未返回的子任务结果。

### 3.11 2026-12-28 七项界面交互修改与多格式集成验证（已提交于 11ae64c）

- **七项用户修改（均已实现）**：
  - 新建歌单：压缩标题栏高度、标题/副标题改为同排换行；`show_preview_details(compact, modal_height)` 在 Compact 或模态高度 <500px 时仅显示封面拼贴，宽屏高模态保留名称/创建者/数量摘要。
  - 统一操作进度：新增 `operations.rs` 的 `OperationTracker`/`OperationKind`/`operation_segments`，活动超过 150ms 才在右下角显示 `xmusic-operation-progress` 卡片；扫描、在线搜索、在线音频准备均有进度；瞬时收藏/歌单操作只做状态更新与结果 Toast，不闪进度条；Toast 移除倒计时进度段，避免与进度卡混淆。
  - 最近播放顺序刷新：`AppState::record_recent()` 恢复立即更新底层历史；`XMusicApp::recent_view_ids` 在进入 Recent 页时生成快照，页面渲染使用 `recent_page_tracks()`，因此在 Recent 页内双击播放时当前列表顺序不变，离开再重新载入 Recent 后刷新为新顺序。
  - 双击播放：`AccessibleControl::a11y_activate_row` 向行回调传递 `ClickEvent::click_count()`；`row_play_requested` 规定鼠标必须 `click_count >= 2` 才播放，键盘 Enter/Space 保持可激活；已接入通用 `track_table`、在线搜索结果行、队列抽屉行，单击仅聚焦行，Ctrl/Shift 选择保持可用。
  - 移除左下角入口：侧栏宽屏与 Compact 均删除“已同步”和底部设置入口；设置仍可通过标题栏齿轮与 `Ctrl+,` 打开/返回。
  - 合并随机与循环：删除播放条/歌单页独立随机按钮；`AppState::cycle_playback_mode()` 按 `循环关闭 → 列表循环 → 随机播放（列表循环+随机）→ 单曲循环 → 循环关闭` 循环；播放条随机态显示随机图标与“随机播放”文案，Tooltip/ARIA 同步。
  - 本地音乐页精简：移除“本地曲库已就绪”大图标与大标题，存储卡压缩为“本地音乐占用”标签 + 同步状态徽章 + 数量/时长/音质/格式统计。
- **多格式真实集成测试（`crates/x-music-engine/tests/multiformat.rs`，10 项）**：覆盖 Ogg Opus（含标签）、CAF Opus、MP4 Opus；WavPack 16-bit 立体声整型、单声道浮点、4 声道多声道、`.wv`+`.wvc` 混合校正对；Musepack SV7（`.mp+`）/SV8（`.mpc`/`.mpp`）；MKA Opus 标签、WebM Opus、含 VP9 视频轨与默认 MP2 音轨+非默认 Opus 音轨的 MKV；MP1/MP2 合法真实帧解码。测试校验扫描/探测时长与声道、非静音解码与真实回放（本机默认输出设备回放至 `TrackEnded`，音量 0；若设备不可用会打印跳过日志）。尚未覆盖 WavPack DSD 拒绝、Musepack 长文件内存、人工听音。
- **扫描层修复**：WavPack 探测改为优先 OxideAV 真实流信息，`probe_wavpack_info()` 对多声道补 `stream_channel_geometry`/`stream_channel_info` 回退，`inspect_audio_file()` 对 WavPack 用探测值覆盖 lofty 的缺失字段；CAF/MP4/Opus 容器 lofty 失败或字段为 0 时，通过 `probe_symphonia_info()` 补齐时长/采样率/声道，CAF/MP4 内的 Opus 现可被扫描并正确标注格式（CAF→`Caf`、MP4→`M4a`）。测试断言已加严到校验 CAF/MP4 扫描与 WavPack 4 声道。
- **本机 GUI 冒烟（UIA/Win32 + PrintWindow OCR，非完整人工视觉验收）**：实际启动 `cargo run -p x-music-app`；960×640 与 1120×720 窗口可渲染；侧栏底部无“已同步/设置”；新建歌单弹窗在 960 宽度仅显示封面、1120 宽度显示完整预览；播放条仅保留合并后的循环/随机按钮，键盘激活序列为 `随机播放 → 单曲循环 → 循环关闭 → 列表循环`；本地曲库首行、队列行双击后开始播放/暂停，单击不播放；最近页双击播放后当前顺序不变、重新点击“最近播放”后该曲置顶；在线搜索输入后右下角出现“正在搜索在线音乐…”进度卡并在请求结束后消失。

### 3.12 2026-12-28 音乐库/本地音乐虚拟列表滚动修复（已提交于 e6c5425）

- **根因**：GPUI `ScrollHandle::offset().y` 向下滚动为负值；`track_table()` 直接把偏移传给 `virtual_row_range()`，后者又做 `max(0.0)`，导致滚动后仍按 `scroll_top = 0` 只渲染前 19 行，后续区域为空白。
- **修复**：新增 `scroll_top_from_offset(offset_y)` 将 GPUI 负偏移换算成正向滚动距离，`track_table()` 统一使用；该列表同时服务音乐库、本地音乐、歌单、搜索、最近与收藏页。
- **验证**：`cargo test -p x-music-app --quiet` 80 通过；`cargo check --workspace`、`cargo test --workspace --quiet` 190 通过；真实窗口 UIA 滚动验证音乐库与本地音乐在顶部、中段、底部均连续显示对应歌曲，底部可见到最后一首（“如果明天”）。

### 3.13 2026-12-28 统一主题化垂直滚动条（已提交于 e6c5425，后续交互改进未提交）

- **问题**：GPUI `overflow_y_scroll()` 只处理滚轮/触摸板滚动，不绘制滚动条；此前所有滚动区域只能靠滚轮操作，没有可视轨道/滑块，也没有拖动或点击轨道跳转。
- **实现**：新增 `crates/x-music-app/src/components/scrollbar.rs`。`vertical()` 根据 `ScrollHandle` 的 `max_offset`、`bounds` 与负 `offset` 绘制主题化轨道/滑块，返回 `Role::ScrollBar` 语义节点；`thumb_metrics()` 负责最小滑块高度、轨道可用行程与位移换算，并有 2 项单测。`XMusicApp` 新增 `ScrollbarDragState` 与 `begin_scrollbar_drag`/`drag_scrollbar_to`/`end_scrollbar_drag`，根节点统一处理左键拖动与松开（含移出窗口）。接入主内容区（覆盖音乐库/本地音乐/歌单/搜索/最近/收藏/歌单库所有页面）、侧栏歌单列表、队列抽屉、歌词面板、添加到歌单弹窗、新建歌单候选/已选/详情/Compact 弹窗滚动区；新增 `A11yScrollbar` 双语无障碍标签。
- **验证**：`cargo test -p x-music-app -p x-music-i18n --quiet` 通过（app 82、i18n 10）；`cargo check --workspace`、`cargo test --workspace --quiet` 192 通过；真实窗口 UIA 验证 `xmusic-content-scrollbar`、`xmusic-queue-scrollbar`、`xmusic-create-candidate-scrollbar` 出现且坐标有效，主内容滚动条点击轨道约 70% 处与拖动到 95% 处均正确跳转/滚动歌曲列表。侧栏歌单、弹窗已选/详情、歌词等滚动条复用同一组件，尚待构造足够长内容做完整视觉验收。
- **2026-12-28 后续修复（未提交）**：用户要求把“播放队列”文本统一改为“播放列表”，并反馈播放列表滚动条不起作用。`x-music-i18n` 将 `PlayerQueue`/`QueueEmptyTitle`/`QueueEmptyBody`/`A11yCloseQueue` 中英文同步改为播放列表语义（`Playlist`/`Your playlist is empty`/`Close playlist`）；`scrollbar.rs` 将滚动条命中区从 10px 加宽到 14px、滑块从 6px 加宽到 8px 并提高对比度（`text_muted`），增加 `.occlude()` 与滚动条自身的 `on_mouse_move`/`on_mouse_up` 处理，并保留根节点全局拖动兜底。真实窗口 UIA 验证：播放列表工具提示、抽屉标题与关闭按钮均为“播放列表/关闭播放列表”；滚动条 UIA 宽度 21px（150% DPI 下 14 逻辑像素）；先点击轨道顶部，再从 20% 拖到 80%，可见首行由 `J.S. BACH: AIR...` 变为 `光年之外`，拖动生效。

### 3.14 2026-12-28 本地音乐重新选择文件夹改为替换根目录（未提交）

- **产品语义**：`choose_local_folder()` 选中的文件夹列表不再追加到 `local_roots`，而是作为新的唯一扫描根目录替换旧集合；行为等同于对所选目录执行一次重新扫描。Local 页“重新扫描”改为显式传入当前 `local_roots`，只重扫当前根目录，不改变根目录集合。
- **实现**：`XMusicApp::start_local_scan()` 现在规范化并直接使用传入的权威根目录；扫描结束后 `sync_local_tracks_preserving(incoming, outcome.roots, &failed_paths)` 将 `local_roots` 更新为新集合。旧根目录中不再出现在扫描结果的曲目会从本地库、歌单引用、最近播放和播放队列中清理；同一路径仍在所选集合内时保留原 ID/喜欢/添加时间；在线下载缓存曲目不受扫描根目录替换影响；扫描失败范围保护与取消事务语义保持不变。
- **验证**：新增 `x-music-core` 回归测试 `replacing_local_roots_removes_previous_tracks_and_references`，验证旧根目录曲目/歌单引用/最近/队列清理及新根目录替换。`cargo test --workspace --quiet` 通过 **193** 个测试（app 82、core 44、engine 57、i18n 10）；真实原生文件夹选择器替换流程未人工跑，沿用手动验收项。

## 4. 尚未完成的工作

### 4.1 人工验收（当前唯一主要缺口，勿误报为已完成）

- **Windows GUI 实机验收**：四主题 × 双语 × 三断点（960×640、1120×720、≥1360）、字体回退、高 DPI、滚动、hover/pressed/focus/disabled、标题栏按钮/拖动、Compact 歌词抽屉、模态/Toast/内联新建、全部歌单页、右键菜单/拖放/虚拟列表现场操作。
- **本地播放验收**：点击 Library/Local 导入按钮、原生文件夹选择器、空目录/大目录/无权限目录/重复目录、扫描进度与取消、扫描完成/失败 Toast；真实 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf 以及本轮新增 Opus/WavPack/Musepack/MKA/MKV/WebM/MP1/MP2 的扫描、元数据、播放/暂停/seek/音量/切歌/随机/循环/自动下一首/crossfade；缺失文件标记与重扫；真实封面在 UI 的显示/裁切/回退/拼贴；歌词高亮/点击 seek/翻译开关/纯文本。
- **系统集成验收**：托盘图标/右键菜单/左键显示/退出；媒体键在真实 Windows 桌面上的响应；开机/焦点切换/多窗口下的行为；注意 Windows 系统媒体控制（SMTC）的元数据/缩略图未实现（可选 P1）。
- **键盘/IME/读屏**：Tab 顺序、模态焦点陷阱与归还、Space 兜底、真实中文 IME 组合/候选/提交/取消、AccessKit 角色/名称/状态/Toast 播报。
- **持久化端到端**：真实 Windows 跨进程重启、退出 flush、坏文件隔离、只读 ACL/锁冲突、异常退出 `.tmp`、`local_roots/local_sources`/`provider_preferences`/歌单顺序/队列恢复。

### 4.2 已知技术限制（非人工验收阻塞）

- **在线 Provider**：已改由社区多源 Provider 提供网易/QQ/酷狗/酷我搜索与社区线路取流，并接入播放/歌词/封面/持久化缓存；真实应用内点击播放/下载缓存/离线重启、失败重试、限流/断网、社区线路长期可用性与版权合规仍待人工验证；界面按要求不显示来源/Provider。
- **Windows SMTC/任务栏媒体缩略图**：未实现（托盘与全局媒体键已实现）。
- **演示数据策略**：已按用户要求全部移除生产环境演示曲目/歌单/模拟播放兜底；历史持久化中的演示行会在加载清洗时删除。仅测试 fixture 使用小型测试曲目。
- **工程整理**：`cargo fmt --all -- --check` 仍失败；残余 dead-code/unused 警告（约 22 个，含已不再渲染的 `provider_card`/`provider_capability_labels` 与若干历史辅助）；未全仓格式化。

### 4.3 用户新增界面与交互修改（2026-12-28，已实现并完成冒烟）

- [x] **新建歌单界面**：降低标题区域高度；空间有限时，封面区域只显示封面图片。
- [x] **统一操作进度**：所有操作在右下角显示进度，包括收藏等操作；瞬间完成的操作不显示进度条。
- [x] **最近播放顺序刷新**：点击最近播放中的曲目时不要立即排到最上方，仅重新载入界面后才刷新顺序（覆盖 §3.9 中离开最近页后仍实时更新顺序的旧行为）。
- [x] **所有歌曲播放交互**：单击不播放，改为双击播放。
- [x] **移除左下角入口**：删除左下角的“已同步”和“设置”。
- [x] **合并随机与循环控制**：移除独立随机按钮，将随机歌曲合并到列表循环按钮中。
- [x] **本地音乐页精简**：移除“本地曲库已就绪”的大图标，不再展示该提示。

## 5. 修改过的主要文件（本轮重点）

| 路径 | 修改目的 | 状态 |
| --- | --- | --- |
| `crates/x-music-engine/src/library.rs` | 扫描进度/取消（`ScanProgress`、`scan_roots_controlled`） | 47 engine 测试通过 |
| `crates/x-music-engine/src/playback/mod.rs` | crossfade、队列/事件/输出修复；导出内部探测供扫描层回退 | 57 engine 测试通过 |
| `crates/x-music-engine/src/playback/output.rs` | 输出流/错误/音量/crossfade 跨回调修复 | 编译/测试通过 |
| `crates/x-music-engine/src/playback/decoder.rs` | 5.1/多声道降混；WavPack 多声道探测回退；Symphonia 属性探测供 CAF/MP4 Opus 扫描 | 57 engine 测试通过（含 10 项多格式集成测试） |
| `crates/x-music-engine/src/provider.rs`（新） | Provider 协议/注册表、下载缓存重试修复 | 47 engine 测试通过 |
| `crates/x-music-engine/src/provider_community.rs`（新） | 社区多源 Provider（四平台搜索/线路回退/歌词/封面） | 47 engine 测试通过；四平台真实接口探针通过；app 内未人工验收 |
| `crates/x-music-engine/src/lib.rs` | 导出 `ScanProgress`/`scan_roots_controlled`/provider 类型 | 编译通过 |
| `crates/x-music-core/src/lib.rs` | 可见性、扫描失败保护、随机/循环队列、隐藏曲目索引映射、批量操作、纯文本歌词；合并随机/循环切换；最近播放底层即时更新 | 43 测试通过 |
| `crates/x-music-core/src/persistence.rs` | 队列索引重映射、隐藏曲目过滤、provider 偏好/crossfade/root 清洗测试 | 33 测试通过 |
| `crates/x-music-app/src/app.rs` | 扫描保护接线、队列映射、只读状态、退出 flush、在线元数据重试、音频输出重建、多选/批量/右键/拖放、托盘/快捷键；操作追踪、最近页快照、双击播放/合并模式入口 | 编译通过；79 app 单测通过；本机 UIA 冒烟通过部分交互，未完整人工验收 |
| `crates/x-music-app/src/operations.rs`（新） | `OperationTracker`/`OperationKind`/`operation_segments`：150ms 延迟显示、瞬时操作不显示进度条 | 3 新增单测通过；app 在线搜索进度卡已实测 |
| `crates/x-music-app/src/system.rs`（新） | Windows 托盘图标/菜单与全局媒体键；托盘改用嵌入应用图标 | 编译通过；托盘窗口创建/NIM_ADD 已验证；菜单/热键未人工验证 |
| `crates/x-music-app/src/components/pages.rs` | 曲目表多选/右键/拖放/虚拟范围/缺失/音频/扫描横幅；双击播放与本地页精简 | 编译通过；本地曲库双击/最近页已 UIA 冒烟 |
| `crates/x-music-app/src/components/overlays.rs` | 批量操作栏/上下文菜单/模态批量确认/Toast；右下角统一操作进度卡（Toast 无倒计时条） | 编译通过；在线搜索进度卡/本地队列双击已 UIA 冒烟 |
| `crates/x-music-app/src/components/settings.rs` | reduce_motion 真实开关、crossfade 预设、Provider 卡片 | 编译通过；未人工验收 |
| `crates/x-music-app/src/components/{player_dock,sidebar,search_page,discover,create_playlist,playlist_page,lyrics_panel,mod}.rs` | 禁用态、真实拼贴、Toast 避让、歌词来源/空态、可见性/批量/拖放/虚拟列表；合并循环/随机、移除侧栏底部入口、歌单弹窗精简、行点击计数回调 | 编译通过；播放模式/歌单弹窗/侧栏已 UIA 冒烟 |
| `crates/x-music-app/src/{theme,covers,icons,main,storage,titlebar}.rs` | 空库默认状态、只读状态、退出接口、封面/图标、标题栏禁用态、`mod system` | 编译/测试通过 |
| `crates/x-music-app/build.rs`、`assets/x-music.rc`、`assets/x-music.ico`（新） | 嵌入 Windows 图标资源 ID 1 供标题栏/任务栏/资源管理器使用 | 构建成功；exe 可提取 16/24/32/48/64/128/256 图标；运行窗口类图标非空 |
| `crates/x-music-i18n/src/lib.rs` | 扫描/音频/多选/右键/批量/Provider/系统托盘文案、单周复数与只读版本提示；操作进度文案 | 10 测试通过 |
| `crates/x-music-app/Cargo.toml`、`Cargo.lock` | app 引入引擎；Windows 目标引入 `windows-sys 0.61`；build-dependency `embed-resource` | 编译通过 |
| `crates/x-music-engine/Cargo.toml`（本轮多格式） | `symphonia` 升级到 `0.6.1`（`all`）；新增 `symphonia-opus 0.1.3`、`oxideav-wavpack 0.0.6`、`oxideav-musepack 0.0.5`；dev 依赖 `opus-pure 0.2.7` | `cargo check --workspace` 通过；新格式未真实音频验收 |
| `crates/x-music-engine/src/media_probe.rs`（新） | Symphonia 0.6 探测封装、Opus codec 注册（`Tier::Fallback`）、轨道信息/时长/时间基与手动 gapless 选项 | 编译通过；未接真实文件测试 |
| `crates/x-music-engine/src/library.rs`（本轮多格式） | `MediaFormat` 新增 `Mp1/Mp2/Opus/WavPack/Musepack/Matroska`；扩展名映射；Matroska 元数据/封面/歌词读取；WavPack/CAF/MP4/Opus 扫描回退补齐 | 57 engine 测试通过（含 10 项多格式集成测试）；16 徽章 UI 未目视验收 |
| `crates/x-music-engine/src/playback/decoder.rs`（本轮多格式） | WavPack StreamReader（含 `.wvc`）、Musepack 整文件解码切片、Symphonia 0.6 通用解码 + 手动 trim/Opus pre-skip/seek 补偿；`probe_audio_info` WavPack 探测与多声道回退 | 57 engine 测试通过；10 项多格式集成测试含真实回放；未人工听音 |
| `crates/x-music-core/src/lib.rs`（本轮多格式） | `AudioFormat` 扩为 16 种（`Mp1/Mp2/Opus/WavPack/Musepack/Matroska`），`ALL/label` 同步 | 43 core 测试通过；UI 16 徽章布局未验收 |
| `crates/x-music-engine/tests/multiformat.rs`（新） | Opus（Ogg/CAF/MP4）、WavPack（整型/浮点/4 声道/`.wvc`）、Musepack SV7/SV8、Matroska MKA/WebM/MKV、MP1/MP2 真实扫描/探测/解码/回放测试 | 10 项集成测试通过；本机默认输出设备回放至 TrackEnded；WavPack DSD 拒绝/Musepack 长文件未覆盖 |
| `crates/x-music-app/src/{app,storage}.rs`、`provider_community.rs`（本轮多格式） | 格式映射/在线缓存扩展名/流质量判断同步支持 `opus/wv/mpc/mka/mp1/mp2/oga` | 编译/单测通过；在线缓存与新格式播放未实测 |

## 6. 当前实现思路和重要技术决策

1. **核心状态单一事实来源 + 引擎旁路驱动。** 队列、历史、收藏、歌单、持久化留在 `x-music-core`/`XMusicApp`；`PlaybackEngine` 负责真实音频输出与事件。本地曲目通过 `Library.local_sources` 映射 `TrackId`，在线曲目走 Provider 下载缓存；不存在演示曲目或模拟播放兜底。
2. **本地同步按路径稳定 ID。** 扫描线程产出 `(path, Track)`，核心保留用户态字段、清理失效来源并重映射队列；`local_roots/local_sources` 持久化；扫描增加进度回调与取消令牌，UI 只通过 `mpsc` 轮询，不阻塞渲染。
3. **可见性统一在 core。** 只有带 `local_sources` 的本地曲目与在线曲目可见/可播放；无来源本地行不可见，避免旧数据变成假播放内容；UI 统一调用 core 可见性集合。
4. **多选/右键/拖放/批量保持单一状态。** 选择集合、上下文菜单、批量模态与拖放状态都在 `app.rs`；组件只传事件到 app 方法；持久化顺序通过 core 方法写回。
5. **Provider 边界。** 引擎定义稳定可选 Provider 协议与注册表；偏好存 core `Settings.provider_preferences`；UI 只基于 `ProviderCapabilities` 展示；不写死某家服务，失败按 provider 隔离。
6. **Windows 系统集成隔离在 `system.rs`。** 独立消息循环线程 + 隐藏消息窗口 + `windows-sys`（仅 Windows 目标依赖）；托盘/热键命令经 channel 到 GPUI 主线程 `tick` 轮询；中英文文案由 app 推送，模块本身不硬编码用户文案；退出时清除托盘图标/注销热键。
7. **持久化严格分层。** core 纯数据清洗，`storage.rs` 负责磁盘原子写/隔离/锁重试/节流，`app.rs` 只接线；不改变 schema v1 兼容策略。
8. **既有无障碍/焦点/响应式/主题纪律沿用。** 稳定 FocusKey、模态陷阱与归还、真实断点重排、四主题令牌化、用户文案全走 i18n。
9. **已核实的 GPUI 限制。** `Div::on_click` 不自动聚焦；无 `aria_disabled`/live-region 便捷 API；Windows 标题栏继续 `WindowControlArea` + `app_owns_titlebar_drag`；不引入未验证的窗口/动画 API。
10. **封面缓存决策。** 不把图片字节写入 `state.json`；app 将引擎 `CoverArt` 写入状态目录同级 `covers/`，FNV-64 内容哈希命名，非法/过大图片忽略并回退主题封面。
11. **多格式解码坚持纯 Rust、无 C/FFI。** Symphonia 0.6 + `symphonia-opus`（MPL-2.0）覆盖 Opus 与 MKV/WebM 解封装；WavPack 用 `oxideav-wavpack`（MIT）、Musepack 用 `oxideav-musepack`（MIT）；`opus-pure`（BSD-3-Clause）仅作为 dev-dependency 供测试生成 Opus 音频，运行时未使用。未引入 GPL/FFmpeg/系统编解码器。
12. **升级 Symphonia 0.5.4 → 0.6.1 的边界。** 仅 `playback/decoder.rs` 与新增 `media_probe.rs` 适配 0.6 的 `AudioDecoder/AudioCodecParameters`、`Probe::probe`、`FormatReader::next_packet` 返回 `Option`、通用缓冲复制与 `Packet` trim 字段；统一 `AudioDecoderOptions::gapless(false)`，由解码层手动处理 `trim_start/trim_end` 并在 `track.delay` 缺失时读取 `OpusHead.pre_skip`，避免双重 trim。
13. **WavPack 与 Musepack 接入策略。** WavPack 使用 `StreamReader` 按块读取，支持 `.wv`（含整型/浮点/多声道）并尝试匹配同名 `.wvc`；DSD-in-WV 当前不转 PCM，直接返回明确错误。Musepack 使用上游 `decode_mpc_stream_tagged` 整文件解码，再按 `source_rate` 与起止时间切片/重采样；后续如遇长文件内存问题需改流式。
14. **Matroska 只处理音频轨。** 通过 Symphonia `MkvReader` 选择默认 Audio track，逐个 manifest track 读取 `codec_params`、时长/采样率/声道；标签/封面从 Symphonia 元数据 revision 读取，缺失回退文件名/侧车歌词；不解析视频帧，不承诺视频渲染。
15. **统一操作进度采用 150ms 延迟激活。** `OperationTracker` 只记录异步/耗时活动；在 `XMusicApp::tick` 推进时钟，overlays 仅显示已持续 >=150ms 的活动，瞬时收藏/歌单操作在同一次同步调用内 begin+finish，结果反馈仍用无倒计时段的 Toast。扫描/在线搜索/在线音频准备由后台状态驱动 finish。
16. **最近页使用视图快照而非冻结历史。** core 的 `record_recent()` 恢复即时更新 `recent_ids`；App 在进入/重新进入 `Route::Recent` 时复制快照到 `recent_view_ids`，页面只读快照，离开页面保留底层新顺序，满足“当前页不立刻重排、重新载入界面后刷新”。
17. **双击播放通过行点击计数统一分派。** `AccessibleControl::a11y_activate_row` 将 GPUI `ClickEvent::click_count()` 传给行；`row_play_requested` 对鼠标要求 >=2，键盘激活传 `None` 保持可操作；单击只给行焦点，不触发播放，Ctrl/Shift 选择仍优先处理。
18. **播放模式收敛为单一循环按钮。** 移除独立随机按钮后，`AppState::cycle_playback_mode()` 维护 `RepeatMode + shuffle` 合法组合：`Off → All → All+shuffle(随机播放) → One → Off`；播放条与歌单页只保留该循环入口，随机态以随机图标和本地化文案表达。
19. **多格式扫描以真实流属性兜底标签缺失。** WavPack 统一走 OxideAV 流索引/几何探测并覆盖 lofty 的多声道缺失；CAF/MP4/Opus 在 lofty 失败或采样率/声道/时长为 0 时回退 Symphonia `probe_symphonia_info`，不为了标签而牺牲可扫描性。

## 7. 已知问题、错误和风险

- **构建状态**：`cargo check --workspace`、`cargo test --workspace --quiet`（193 通过：app 82、core 44、engine 57、i18n 10）、`git diff --check` 通过；`cargo build -p x-music-app` 成功；`cargo fmt --all -- --check` 失败（历史未格式化）；残余警告为 dead-code/unused。
- **系统集成验证有限**：已确认 `system.rs` 隐藏窗口创建成功、`Shell_NotifyIconW(NIM_ADD)=1`、启动 5 秒无崩溃/无 stderr；托盘菜单点击、热键注册/响应、退出清理未人工验证；`FindWindowExW(HWND_MESSAGE, ...)` 探测未定位到消息窗口（消息窗口不参与常规查找），但 `CreateWindowExW`/NIM_ADD 已验证。Windows SMTC/任务栏缩略图未实现。
- **在线 Provider**：社区多源 Provider 与 app 搜索/播放/歌词/封面已接通并通过解析/单测；真实应用内播放/下载/封面/歌词显示、失败/限流/无网络提示、在线曲目切歌队列与重启后离线复用尚未人工验证；社区第三方线路可用性与版权/合规需持续评估。
- **多格式音频（自动集成已补，人工听音未完成）**：新增 `crates/x-music-engine/tests/multiformat.rs` 10 项集成测试，覆盖 Opus Ogg/CAF/MP4、WavPack 整型/浮点/4 声道/`.wvc`、Musepack SV7/SV8、Matroska MKA/WebM/MKV 多音轨、MP1/MP2 的扫描/探测/解码/真实回放；修复扫描层 WavPack 多声道与 CAF/MP4 Opus 元数据缺口。仍未覆盖/验收：WavPack DSD 拒绝样本、Musepack 长文件内存压力、Symphonia 0.6 升级后旧格式应用内真实播放回归、真实人工听音与 16 徽章 UI 布局。WavPack 与 Musepack 当前会把文件读入内存（WavPack 还读取 `.wvc`），大文件内存风险需评估；DSF/DFF 与 WMA 未实现。
- **GUI/交互**：2026-12-28 已在真实窗口完成 UIA/Win32 + PrintWindow OCR 冒烟：960×640/1120×720 启动与主界面、侧栏底部无“已同步/设置”、新建歌单封面精简与宽屏预览、合并随机/循环模式循环、本地曲目与队列行双击播放/单击不播放、最近页双击不立即重排且重新载入后刷新、在线搜索右下角进度卡出现与结束消失；此前已验证 CUE 曲目显示与主题静默切换无 Toast。仍待完整人工验收：四主题×双语×三断点视觉、真实封面/歌词/纯文本/翻译、CUE 区间应用内播放、多选/右键/拖放/虚拟列表、扫描进度/取消/错误横幅、在线播放/缓存跨进程重启、托盘/媒体键、IME/读屏与真实听音。
- **本地库风险**：扫描失败保护已有核心单测，但真实离线盘/无权限目录/锁文件与原生文件夹选择尚未人工验证；大型扁平目录歌词侧车查找仍有 O(N²) 优化空间；封面缓存坏文件/删除/重建跨进程恢复未人工验证。
- **音频/crossfade**：`plays_generated_wav_through_output_stream_to_completion` 在真实输出流上通过；Windows 实际设备切换/独占/无声卡/九格式播放/听感与 crossfade 仍未人工确认；输出流错误后重建路径已修复并有编译/静态覆盖，仍需实机确认。
- **持久化/退出**：已新增 `Drop for XMusicApp` flush 和 ReadFailed/UnsupportedVersion 只读保护，并有 storage 单测；正常关窗跨进程恢复、异常退出 `.tmp`、只读 ACL、真实锁文件仍需人工验证。
- **工作区风险**：代码提交 `e6c5425` 已推送，当前工作区有未提交的播放列表文案、滚动条改进与本地根目录替换逻辑（`crates/x-music-app/src/app.rs`、`crates/x-music-core/src/lib.rs`、`scrollbar.rs`、`i18n/src/lib.rs`、`TASK.md`、`AGENTS.md`）；后续提交前检查 staged 内容，勿带 `target/`、`.serena/`、日志/临时文件；除非用户明确要求不 commit/push。

## 8. 下一步（按优先级）

1. **多格式音频验证收尾（自动测试已完成）**：继续在 Windows 应用内逐一导入并播放 `.opus`、`.wv`（含 `.wvc`/浮点/多声道）、`.mpc/.mp+`、`.mka/.mkv/.webm`（含音轨选择）、`.mp1/.mp2`；人工听音并回归既有 FLAC/MP3/AAC/M4A/OGG/CAF/AIFF/WAV；检查 16 格式徽章在 960/1120/1360 与双语的布局；补 WavPack DSD 拒绝与 Musepack 长文件压力覆盖。
2. **七项界面交互修改收尾（已实现并冒烟）**：在四主题/双语/三断点下复核新建歌单、操作进度卡与 Toast 排布、最近页刷新、双击/键盘播放、侧栏入口移除、合并播放模式和本地页精简；按真实视觉审查结果再修细节。
3. **Windows 实机验收**：四主题 × 双语 × 三断点、字体回退、高 DPI、标题栏、Tooltip、禁用/焦点状态、全页面滚动与长文案；修复问题。
4. **本地库/真实播放人工走查**：文件夹选择、扫描进度/取消/重试、缺失文件、封面显示、歌词同步/翻译/纯文本、全部已支持格式与 CUE 区间播放、seek/音量/切歌/随机/循环/自动下一首/crossfade、错误 Toast/音频错误横幅。
5. **系统集成人工验证**：托盘菜单/左键/右单击/退出清理、全局媒体键、多窗口焦点、启动/退出无残留图标；按需要决定是否补 SMTC/任务栏缩略图。
6. **持久化真实磁盘验证**：跨进程重启恢复 `local_roots/local_sources`、liked/歌单引用与顺序/队列/设置/provider 偏好；坏文件隔离、ACL/锁、异常 `.tmp`。
7. **键盘/IME/读屏验证**：Tab、模态陷阱/归还、Enter/Space、全局快捷键、中文 IME、AccessKit。
8. **在线功能人工验收**：真实应用内搜索（中英文/长查询/无结果/断网/限流）、点击在线结果播放/暂停/seek/切歌/下载缓存、歌词与封面显示、错误 Toast/重试、重启不在库中残留在线临时曲目；确认界面不出现 Provider 名称/接口地址/Provider 卡片。
9. **后续格式决策**：若继续扩格式，优先单独评估 DSF/DFF（DSD→PCM 流式转换、CPU/内存、解码精度）与 WMA（Windows Media Foundation 仅 Windows 且需 COM/异步流，或等待成熟纯 Rust 解码器）；不要用 `rockbox-codecs` 等 GPL/C 依赖绕过许可证/纯 Rust 约束。
10. **后续功能与整理**：按需扩展多 Provider/更多 source、修复在线队列与本地库边界；继续完善空库/导入入门体验；`cargo fmt` 全仓整理仅在用户同意后做。
11. **提交与交接**：只有用户明确要求时，检查 staged diff 后 commit/push。

## 9. 继续工作时需要注意的上下文

- **用户预期**：高审美标准、世界级现代桌面音乐播放器；拒绝模板感与“能编译就算完成”；四主题第一等公民，Editorial Mono 不得照搬暗色玻璃；默认 1120×720、最小 960×640，禁止缩放糊弄。
- **环境与仓库**：Windows + PowerShell，Rust 1.100.1 / edition 2024，GPUI 0.3.0；分支 `main` 跟踪 `origin/main`，当前代码提交 `e6c5425` 且有未提交的播放列表文案、滚动条改进与本地根目录替换逻辑；历史可用性修复/社区源在 `f84442d`，多格式第一轮在 `fa19839`；见 `git status`。
- **权威顺序**：用户最新指令 > 更深层目录 `AGENTS.md`（当前无）> 根 `AGENTS.md` > `TASK.md` 快照 > 历史文档/设计稿。
- **常用数据路径**：`app.state.library.tracks`、`app.state.library.playlists`、`app.state.library.track(id)`、`app.state.library.local_sources`、`app.state.library.local_roots`、`app.state.library.settings.provider_preferences`；度量类型 `LayoutMetrics`，统一用 `app.metrics()`；不要写不存在的 `app.state.tracks`/`app.track(id)`。
- **重点保护**：`main.rs` 透明标题栏与 `WindowControlArea`；`text_input.rs` UTF-16/IME/选区安全；`app.rs` 引擎/扫描线程/托盘/持久化/模态焦点/快捷键守卫；`player_dock.rs` seek/volume 焦点与 `volume_dragging`；`components/mod.rs` 的 `AccessibleControl` 与共享辅助签名；`system.rs` 的 Win32 清理顺序。
- **并行协作**：若启用 worker，必须给出互斥文件写集；共享文件（`app.rs`、`components/mod.rs`、`pages.rs`、`i18n/src/lib.rs`）一次只允许一个写者；主 Agent 必须审查 diff 并复跑 workspace 验证。当前无运行中的 worker。
- **验证命令**：`cargo check --workspace`、`cargo test --workspace --quiet`（当前 193 通过）、`git diff --check`、`cargo fmt --all -- --check`（当前失败，仅记录）、`cargo run -p x-music-app`（启动 smoke 通过；本机可用 UIA/Win32 消息与 PrintWindow OCR 做有限自动化冒烟，但不能替代完整人工视觉/听音/IME/系统托盘验收）。
- **编辑与纪律**：使用 `apply_patch`；不修无关 bug；不做未要求的大重构；不引入未经说明的新依赖（`windows-sys` 已说明并仅限 Windows 目标）；文档/设计资产不要删；不得用注释测试、空实现或吞异常换取变绿；除非用户明确要求，不 commit/push/建分支/开 PR。

## 10. 未验证代码清单（明确标注）

- [ ] **Windows GUI 实机验收**：四主题 × 简体中文/English × 960×640 / 1120×720 / ≥1360、CJK 回退与 tabular 数字、高 DPI、长文案换行/截断/Tooltip、四主题 hover/pressed/focus/disabled/阴影、标题栏拖动/最小化/最大化/关闭、Compact 歌词抽屉；**已做 960/1120 中文窗口启动、侧栏入口移除、新建歌单精简/宽屏预览、合并播放模式、本地/队列双击、最近页延迟刷新、在线搜索进度卡 UIA/OCR 冒烟，其余未验证**。
- [ ] **本地文件夹扫描**：Library/Local 导入按钮、原生文件夹选择器、空目录/大目录/无权限/重复目录、扫描进度/取消/重试、扫描完成/失败/选择失败 Toast、缺失曲目标记。
- [ ] **真实音频**：应用内播放 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf；暂停/恢复/seek/音量/上一首/下一首/随机/循环/自动下一首；crossfade 切换听感；音频错误横幅/设备不可用提示与重试（引擎生成 WAV 真实输出流测试已通过，应用内其余格式/听感未验收）。
- [ ] **多格式音频（自动集成测试已补，人工听音/应用内验收未完成）**：`multiformat.rs` 10 项集成测试已覆盖 Ogg/CAF/MP4 Opus、WavPack 整型/浮点/4 声道/`.wvc`、Musepack SV7/SV8、Matroska MKA/WebM/MKV 多音轨、MP1/MP2 的扫描/探测/解码/真实回放；仍待人工听音、WavPack DSD 拒绝样本、Musepack 长文件内存、seek/trim/暂停恢复边界、Symphonia 0.6 升级后旧格式真实播放应用内回归、`storage.rs` 新扩展名在线缓存跨进程与 Local 页 16 格式徽章三断点布局目视验收。
- [ ] **封面/歌词**：真实内嵌封面缓存、显示、裁切、回退与歌单拼贴；同步/翻译/纯文本歌词高亮、点击 seek、翻译开关。
- [ ] **多选/右键/拖放/虚拟列表**：Ctrl/Shift 与复选框多选、全选/清除、批量收藏/队列/歌单/导入/移除、上下文菜单各动作、自建歌单曲目拖放与队列拖放、长列表滚动与可视范围渲染；**音乐库/本地音乐虚拟列表滚动修复与主内容/队列/新建歌单候选滚动条已完成 UIA 冒烟（含轨道点击/滑块拖动），其余页面滚动与完整视觉未验收**。
- [ ] **在线功能（社区多源）**：应用内在线搜索、点击结果播放/暂停/seek/切歌、320k 下载缓存与重试、歌词/翻译与封面显示、错误/断网/限流提示；确认界面不显示 Provider 名称/Provider 卡片/接口地址；`provider_preferences` 持久化与重启恢复（UI 已隐藏来源设置）。
- [ ] **普通非 local 曲目持久化回归**：core 单测已覆盖；app 保存时剔除在线临时曲目与引用清理需跨进程验证。
- [ ] **Windows 系统集成**：托盘图标可见性/右键菜单/左键显示/退出、托盘文案随语言/播放状态更新、全局媒体键响应、退出后图标与热键清理；任务栏/窗口类图标已嵌入并验证句柄非空，实际视觉效果未人工确认；SMTC/任务栏缩略图未实现。
- [ ] **键盘/IME/读屏**：Tab/Shift+Tab、模态陷阱/归还、队列/候选方向键/Home/End、Enter/Space、全局快捷键与 Space 兜底优先级、真实中文 IME、AccessKit 输出与 Toast 播报。
- [ ] **持久化真实磁盘行为**：`state.json` 加载/保存、节流与失败重试、`Drop`/`on_app_quit` flush、跨进程重启恢复 `local_roots/local_sources`/liked/歌单顺序/队列/设置/provider 偏好、坏文件隔离、只读 ACL/锁冲突、异常退出 `.tmp`。
- [ ] **工程整理**：`cargo fmt --all -- --check` 仍失败；残余 dead-code/unused 警告；未全仓格式化。

## 11. 本次复核记录

复核时间 2026-12-28：分支 `main` / 代码提交 `e6c5425`（前序 `11ae64c`、`8dcfe93`），当前工作区有未提交的播放列表文案、滚动条改进与本地根目录替换逻辑；`cargo test --workspace --quiet` 通过 **193** 个测试（app 82、core 44、engine 57、i18n 10）；`cargo test -p x-music-engine --test multiformat -- --nocapture` 10 项通过、无硬件跳过日志；`cargo check --workspace` 退出 0（既有 dead-code/unused 警告）；`git diff --check` 通过；`cargo fmt --all -- --check` 仍因历史未格式化失败。本轮已在真实窗口中完成 UIA/Win32 冒烟（960×640/1120×720 启动、侧栏入口移除、新建歌单精简/宽屏预览、合并随机循环循环、本地与队列行双击播放、最近页延迟刷新、在线搜索右下角进度卡、音乐库/本地音乐虚拟列表滚动顶部/中段/底部显示完整、主内容/队列/新建歌单候选滚动条出现与轨道点击/滑块拖动，以及“播放列表”命名与播放列表滚动条轨道点击/拖动）。**本次根目录替换通过核心回归测试验证，真实原生文件夹选择器流程未人工跑**；**未完成项：四主题×双语×三断点完整视觉、真实封面/歌词/翻译、CUE 区间应用内播放、多格式应用内人工听音、在线缓存跨进程重启、托盘/媒体键、IME/读屏、持久化 ACL/异常退出、全仓 rustfmt；不得将本记录表述为完整人工验收通过。**
