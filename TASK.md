# X-MUSIC 开发交接

> 更新时间：2026-12-29（Asia/Shanghai）
>
> 当前状态：`main` 与 `origin/main` 已同步至 `5870477`，`v0.0.1` tag 指向 `183bf66`；GitHub Actions Release（run `52429593439`）全部步骤成功，`v0.0.1` Release 已上传 `x-music-v0.0.1-windows-x64.zip`（12,388,463 bytes，内含 `x-music-app.exe` + `README.txt`）和 `x-music-app.exe`（32,907,776 bytes），说明包含 Changelog + 下载/构建信息。工作区现有未提交的播放爆音修复、在线缓存设置，以及边下边播/自动跳过/本地文件删除/歌单删除；本地 `cargo test --workspace --quiet` 207 项通过；发布阻塞已解除。

## 1. 当前任务目标

- 继续维护 X-MUSIC：Windows 优先的现代桌面音乐播放器，固定 Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套一等主题：Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono（浅色纸面）。
- 默认窗口 1120×720、最小 960×640；Compact <1120（64px 侧栏）、Medium 1120..1360（196px 侧栏）、Wide >=1360（224px 侧栏）。
- 本地优先；所有用户可见文案走 `x-music-i18n`（`zh-Hans-CN`、`en-US`）；颜色/材质/阴影/圆角走 `Theme` 令牌。
- 本阶段目标已完成：`v0.0.1` tag 自动生成带 exe/zip 和 Release 说明的 GitHub Release；后续按下一节验收项继续。

## 2. Git、版本与发布状态

- 分支：`main`，跟踪 `origin/main`；当前 `main` 已推送并包含本文档提交。
- `v0.0.1` tag = `183bf66`（`fix: host cpal streams on a dedicated audio thread`），已推送到 `origin/v0.0.1`；tag 历史：`f9a5fdf` → `d4374ba` → `183bf66`。
- 工作区应保持干净（`git status --short` 为空）；不要带入 `target/`、临时脚本或日志。
- 最近提交：
  - `183bf66` fix: host cpal streams on a dedicated audio thread（修复 CI 无音频设备下的 access violation，force-update `v0.0.1`）
  - `d4374ba` ci: allow existing warnings in release workflow
  - `f9a5fdf` chore: release v0.0.1（workspace 版本改为 `0.0.1`，Cargo.lock 同步）
  - `967734f` feat: enforce single instance for release builds
  - `fe87869` feat: refine themes and add release workflow
- Cargo workspace 版本：`0.0.1`（`Cargo.toml` / `Cargo.lock` 已改并提交）。
- GitHub Release 状态：`v0.0.1` 已发布（非 draft / 非 prerelease，target `183bf66222c40bdc05453cb0a085a6777e5773ee`），附件完整且已下载校验 zip 无损：
  - `x-music-v0.0.1-windows-x64.zip`（12,388,463 bytes，内含 `x-music-app.exe` + `README.txt`）
  - `x-music-app.exe`（32,907,776 bytes）
  - 说明：`**Full Changelog**: ...` + 下载/运行/构建信息。
- Actions 运行历史与根因：
  - `52272141474`（`f9a5fdf`）：`Validate workspace` 被 `actions-rust-lang/setup-rust-toolchain` 默认 `RUSTFLAGS=-D warnings` 导致既有 dead-code warnings 变错误；已用 `rustflags: ""` 修复。
  - `52273360673`（`d4374ba`）：`cargo test --workspace --quiet` 在 `x-music-engine --test multiformat` 的 `matroska_mkv_selects_default_audio_track_and_decodes_mp2` 中以 `STATUS_ACCESS_VIOLATION`（0xc0000005）退出。CI 日志与串行复现定位到 `engine_playback_if_available` 的第二次 `PlaybackEngine` 线程调用 cpal `default_output_device()`：无音频设备 runner 上 WASAPI 全局枚举器在首个引擎线程以 STA COM 创建，被后续引擎线程跨线程复用。
  - `52429593439`（`v0.0.1` = `183bf66`）：Release workflow 成功，含 `Validate workspace`、release 构建、打包、生成 notes 与发布。
- 临时诊断分支 `ci-debug` 已删除，未合并到 `main`。

## 3. 已完成的工作

### 背景与视觉
- 四主题背景改为设计稿离线导出的 1920×1200 WebP（`crates/x-music-app/assets/backgrounds/`，由 `design/tools/export-backgrounds.mjs` 从 `design/index.html` 生成）：
  - `aurora.webp`、`neon.webp`、`vinyl.webp`、`editorial.webp`
- 运行时不再用多层椭圆/路径模拟模糊，改用 GPUI `img + ObjectFit::Cover` 绘制 `RenderImage`；启动前同步解码当前主题、后台线程预热其余主题，首帧即含背景。
- Aurora/Vinyl 侧栏透明玻璃化，去掉深色遮罩/右侧竖线；Editorial 竖线与 72px 横网格用 `canvas` 动态对齐实际 sidebar/titlebar；Editorial/Aurora 保持此前已认可的观感。
- Neon/Vinyl 按设计稿补齐：
  - 打包字体：Chakra Petch（4 个权重）、Share Tech Mono、Manrope、Cormorant Garamond 正体/斜体；原有 Sora。
  - Neon：侧栏 01–06 编号、粉色激活条、锐角/小圆角、暗色玻璃表格、青色描边、粉色主按钮、青→粉渐变进度与播放键、等宽数字/标签、标题栏粉色主题名与底边线。
  - Vinyl：金色印章品牌图标、斜体金色主题名、Cormorant 衬线标题/曲名/斜体翻译、金色边框/分隔线、暖色玻璃表格、金渐变主按钮/进度/播放键；歌词面板使用米色纸面 palette。
  - 标题栏、搜索输入框（`InputStyle.font`）、侧栏、筛选条、曲目表、播放栏、歌词面板均接入主题字体/颜色/圆角/组件样式。
- 背景与主题相关验证：四主题 1120×720 抓图、Aurora 960×640、Neon 1360×760 已做有限人工/抓图检查；完整多尺寸/双语/全页面人工验收仍未完成。

### 单实例行为
- 发布构建（`debug_assertions = false`）在 `main` 最开始调用 `system::acquire_single_instance()`：
  - Win32 命名互斥量 `Local\X-MUSIC-SingleInstance`；
  - 已存在实例时查找 `Zed::Window` + `X-MUSIC` 窗口，尝试 `ShowWindow` 恢复、`BringWindowToTop`、`SetForegroundWindow`、`SwitchToThisWindow`、`SetFocus`（配合 `AttachThreadInput`），然后退出当前进程；
  - 发生在 `storage::load()`、音频引擎初始化、托盘/热键注册之前。
- 开发/调试构建（`cargo run` / `debug_assertions = true`）跳过互斥量，允许多个实例。
- Release 构建加 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` 隐藏控制台窗口；debug 保留控制台便于日志。
- `crates/x-music-app/Cargo.toml` 新增 `windows-sys` features `Win32_Security`、`Win32_System_Threading`。
- 实测：debug 启动两次得到 2 个 `x-music-app` 进程；release 启动两次保持 1 个进程；最小化后再次启动可使 `IsIconic` 变为 false（窗口恢复）。

### 音频输出稳定性
- 根因：cpal 0.15.3 的 Windows WASAPI 后端把 `IMMDeviceEnumerator` 存在进程级 `OnceLock` 中，而 COM 对象绑定创建线程的 STA；每个 `PlaybackEngine` 都新建管理器线程，因此在无音频设备 runner（以及应用重试音频输出时重建引擎）第二次调用 `default_output_device()` 会跨线程访问 COM 指针导致崩溃。
- 修复：`crates/x-music-engine/src/playback/output.rs` 增加进程级 `x-music-audio-host` 线程，所有 cpal 流统一在该线程创建/播放/保存，`OutputDevice` 仅持有 `info` 与 `stream_id`，Drop 时通过 channel 请求宿主线程释放；多引擎/多线程请求串行化到同一 COM 线程。
- 新增单测 `output_requests_from_multiple_threads_share_one_audio_host`，从 3 个线程并发请求输出流并接受真实设备成功或无设备 `Audio` 错误，不依赖 CI 音频硬件。
- 播放爆音修复（工作区未提交）：`SharedOutput` 增加 20ms 主增益线性渐变（`OUTPUT_FADE_MS`）；起播/恢复/切歌/seek 从 0 淡入到配置音量，暂停/停止先淡出到 0 再冻结/清理传输，音量调节也走同一渐变；`fill_output` 按帧推进并在无采样且目标为 0 时安全归零。新增 `master_gain_ramps_up_to_volume_and_back_down_to_silence`、`zero_volume_still_consumes_frames_and_advances_playback`、`pause_and_stop_fade_gain_out_before_silencing` 回归测试。

### 在线歌曲缓存设置（工作区未提交）
- `Settings` 新增持久化字段 `online_cache_dir: Option<String>`（默认 `None`，schema v1 兼容；`sanitize_settings` 去空白/控制字符并限制 1024 字符）。
- `storage` 新增 `online_cache_dir(configured)`、`online_cache_size(dir)`、`clear_online_cache(dir) -> OnlineCacheClearReport`；下载/既有缓存查找均改为使用当前配置目录（默认仍为 `%APPDATA%\X-MUSIC\online`）。清缓存只删除 X-MUSIC 命名的 `online-<8/16位十六进制>.*`（含 `.part-*` 临时下载），不碰同目录其他文件。
- 设置页“数据与恢复”新增在线歌曲缓存块：显示当前路径与占用空间、更改目录（系统文件夹选择器）、恢复默认；清除采用内联二次确认，完成后刷新大小。
- 清除后调用 `AppState::purge_missing_cached_sources()` 移除文件已缺失的缓存来源及其曲目、歌单/最近/队列引用；删除失败的文件保留条目并在 Toast 提示部分失败。
- 新增/更新测试：`online_cache_size_and_clear_only_touch_cache_files`、`online_cache_path_is_stable_per_provider_and_remote_track`、`purge_missing_cached_sources_cleans_library_playlists_and_queue`、settings `online_cache_dir` 持久化清洗、`format_storage_size` 本地化格式。

### 在线边下边播与删除交互（工作区未提交）
- 边下边播：`download_url_to_file_streaming` 直接写入最终缓存路径 + `.downloading` 标记，每 64KB 回传进度；首次达到 128KB 且 `can_probe_audio` 成功时发送 `AudioStreaming` 事件，引擎用 `GrowingSource` 在读到文件尾部时等待下载追加，完成后无缝继续播放。失败时清理部分文件并 `StreamWait.fail()`，引擎报错后自动跳下一首。
- 清理缓存后重新播放在线歌曲会重新走流式下载；`cached_audio_ready` 拒绝仍带 `.downloading` 标记的文件。
- 自动跳过：`AppState`/`XMusicApp` 增加 `auto_skip_track`，本地文件缺失、在线解析/下载失败或流式解码失败时自动推进下一首，循环用完则停止并提示 `ToastNoPlayableTrack`；`auto_skipped_tracks` 防无限循环。
- 本地文件删除：右键菜单“删除本地文件”需二次确认；确认后先停止占用引擎（若正在播放/被引用），删除磁盘文件并移除曲库/歌单/最近/队列引用（`AppState::remove_local_source`），支持同路径 CUE 多条目。
- 歌单删除：用户歌单详情页“删除歌单”内联确认，`AppState::delete_playlist` 只移除歌单本身，不删歌曲/源文件；若正在查看该歌单则回到歌单列表，播放队列不受影响。

### 发布工程
- 新增 `.github/workflows/release.yml`：
  - 触发：push tag `v*` 或 `workflow_dispatch`（输入 tag）；
  - `windows-latest`、Rust 1.100.1、`Swatinem/rust-cache@v2`；
  - 步骤：Checkout → Install Rust toolchain（`rustflags: ""`）→ Cache Cargo → `cargo test --workspace --quiet` → `cargo build --release -p x-music-app` → 打包 `dist/x-music-$tag-windows-x64.zip`（含 exe + `dist/README.txt`）→ `gh api releases/generate-notes` 生成变更日志并追加下载/运行/构建信息 → `softprops/action-gh-release@v2` 上传 zip 和单独 exe。
- `README.md` 更新发布下载/流程说明、修正顶部过时状态；`AGENTS.md` 加单实例约束与资产路径。

## 4. 验证基线

- 本地自动检查（当前工作区，含未提交播放增益渐变与在线缓存设置）：
  - `cargo test --workspace --quiet`：207 通过（app 88、core 47、engine 62 = lib 52 + integration 10、i18n 10）。
  - `cargo check --workspace`：通过，仍有既有 dead-code/unused 警告（约 18–22 条）。
  - `git diff --check`：通过。
  - `cargo fmt --all -- --check`：仍因历史未格式化源码失败；未经用户同意不做全仓格式化。
- 远端 Release 验证（run `52429593439`，`v0.0.1` = `183bf66`）：
  - `Validate workspace` 成功（同一 runner 上此前的 `STATUS_ACCESS_VIOLATION` 已消失；诊断分支也先在 windows-latest 上跑通 `cargo test -p x-music-engine --quiet` 与 `multiformat --test-threads=1`）。
  - `cargo build --release -p x-music-app`、打包、`releases/generate-notes`、`softprops/action-gh-release@v2` 均成功。
  - 已通过 API 核对 Release 附件与说明，并下载 zip 执行 `unzip -t` 与 `unzip -l`：`x-music-app.exe` + `README.txt` 均 OK。
- 仓库级自动检查与 Release 资产已验证；播放增益渐变与在线缓存设置已有自动测试，但真实桌面听音、设置页在四主题/中英文/三断点下的视觉与文件夹选择器/清除交互尚未人工验收；单实例置前、主题/IME 等人工验收仍未完成，**不等于完成全部验收**。

## 5. 修改过的主要文件及目的

- `crates/x-music-app/src/components/background.rs`：离线 WebP 背景的同步预解码/缓存/预热；GPUI `RenderImage` 绘制；Editorial 规则线 `canvas`。
- `crates/x-music-app/assets/backgrounds/*.webp`：四主题 1920×1200 背景资源。
- `design/tools/export-backgrounds.mjs`：从设计稿导出四主题背景（Playwright 截图 + Sharp WebP）。
- `crates/x-music-app/assets/fonts/*`：新增 Chakra Petch / Share Tech Mono / Manrope / Cormorant Garamond TTF。
- `crates/x-music-app/src/theme.rs`：主题 tokens（圆角/边框/面板/阴影/进度条/歌词 paper palette）与 per-theme 字体/材质 helper。
- `crates/x-music-app/src/main.rs`：字体注册；启动前背景预解码；release 单实例入口；release `windows_subsystem`。
- `crates/x-music-app/src/app.rs`：背景预热调用、`LoadResult` 注入 `XMusicApp::new`、主题切换同步预加载、输入字体。
- `crates/x-music-app/src/system.rs`：Win32 单实例互斥量、已有窗口恢复/前置；非 Windows 仍为 stub。
- `crates/x-music-app/src/text_input.rs`、`components/titlebar.rs`、`components/sidebar.rs`、`components/pages.rs`、`components/search_page.rs`、`components/player_dock.rs`、`components/lyrics_panel.rs`：主题字体/文字效果/圆角/玻璃表面/进度条/纸面歌词等。
- `crates/x-music-engine/src/playback/output.rs`：进程级单线程音频宿主（创建/释放 cpal 流，规避 WASAPI COM 枚举器跨线程）与多线程回归测试。
- `.github/workflows/release.yml`：自动测试、构建、打包、生成自动 notes + 自定义说明、发布 Release。
- `README.md`、`AGENTS.md`、`TASK.md`：发布/使用说明与交接基线。
- `Cargo.toml`、`crates/x-music-app/Cargo.toml`、`Cargo.lock`：image 依赖与 dev opt-level、workspace 版本 0.0.1、windows-sys features。

## 6. 当前实现思路与重要技术决策

- 背景：离线烘焙设计稿的 blur/grain/SVG 效果为 WebP，运行时只做 GPU 图片合成，避免 `resvg` 在 UI 线程处理全屏 SVG 模糊导致卡顿；同步预解码当前主题以保证首个绘制帧有背景，其他主题后台预热避免切换延迟。
- 主题：所有通用组件继续消费 `Theme` tokens/helper；Aurora/Editorial 视觉保持，Neon/Vinyl 通过 tokens + 组件分支匹配设计语言；Vinyl 歌词面板在 render 入口使用 `lyrics_palette()` 复制主题并覆盖纸面颜色。
- 单实例：release 才启用；检查必须在任何状态/音频/托盘初始化之前；窗口查找用 GPUI 的窗口类 `Zed::Window` 加标题 `X-MUSIC`，避免误命中托盘隐藏窗口（其标题也叫 `X-MUSIC`）。
- Release：GitHub Actions 使用 `softprops/action-gh-release@v2`；自动 notes 由 GitHub `releases/generate-notes` API 生成后追加下载说明；打包说明文件 `dist/README.txt`。
- 音频输出：cpal 0.15.3 的 WASAPI 枚举器是进程级静态且 COM 绑定线程，不能从多个 `PlaybackEngine` 管理线程直接调用；统一经 `x-music-audio-host` 线程创建/保存/释放流，升级 cpal 前不要移除该隔离层，除非确认上游修复。
- 本地验证注意：Windows 上 release 构建偶尔出现 `build_script_build`/文件被占用（杀毒/文件锁），可通过 `cargo clean --release` 或重试解决；不要误判为代码错误。

## 7. 已知问题、错误与风险

1. **单实例置前未完整人工验收**：恢复最小化已验证（`IsIconic=false`）；在无交互/headless 测试中 `GetForegroundWindow` 未切到目标窗口，需要在真实桌面双击/开始菜单重复启动确认前台聚焦与焦点归还。
2. Release 未代码签名，Windows SmartScreen 可能提示；`.github/workflows/release.yml` 目前仅 windows-x64，不含 macOS/Linux 包。
3. 既有 UI 人工验收未完成：四主题 × 双语 × 960/1120/1360、全页面 hover/focus、真实封面/歌词翻译、CUE 应用内流程、真实听音/crossfade、在线 Provider 缓存重启、托盘/媒体键/IME/读屏。
4. 代码仍有一批 dead-code/unused warnings；`cargo fmt --all -- --check` 仍失败；避免在全量格式化前把格式化 diff 混入功能提交。
5. 跨平台未实现/未验证：`build.rs` 无条件编译 Windows `.rc`，`system.rs` 非 Windows 托盘/热键为 stub，单实例只有 Win32 实现，字体回退含 Windows 字体名，路径比较有 Windows 大小写不敏感假设；macOS/Linux 仅讨论过可行性。
6. Release workflow 使用第三方 Action 的 major tag（`@v4`/`@v1`/`@v2`），后续可考虑 pin commit SHA 增强供应链安全。
7. cpal 0.15.3 的 WASAPI 枚举器是进程级静态且 COM 绑定线程；当前通过单线程音频宿主规避，后续升级 cpal 时需回归验证多引擎/重试音频输出路径。

## 8. 下一步（按优先级）

1. 在真实桌面验证 release 单实例二次启动恢复/置前/聚焦；确认 debug 多实例不受影响。
2. 做一次四主题 × 中英 × 960/1120/1360 的实际窗口视觉验收，重点检查 Neon/Vinyl 新字体/圆角/表格/歌词纸面与文字可读性。
3. 按原项目清单继续人工验收：本地库扫描/真实播放/格式与 CUE/歌词/crossfade/在线缓存重启/托盘与媒体键/IME。
4. 若启动跨平台：先做 macOS/Linux CI 编译门禁（隔离 `build.rs`、字体回退、路径比较、单实例、托盘 stub），再做真实窗口和打包；不要直接宣称三平台完成。
5. 如需重发 `v0.0.1` 或发布新版本：push tag `v*`（或 `workflow_dispatch` 输入 tag），并核对 Release 附件与 notes；发布后同步更新版本号与本文档基线。
6. 未经用户明确同意不做全仓 `cargo fmt`。

## 9. 继续工作注意事项

- 先读 `AGENTS.md`、本 `TASK.md`，再查 `docs/functional-design.md` / `docs/internationalization.md`；保持改动聚焦。
- 当前工作区应保持干净；新临时脚本/截图放 `target/tmp/`（被忽略），不要提交 `target/`、`.serena/`、日志。
- 四个主题背景资源与字体是已跟踪资产，不要删除或覆盖成临时文件；修改背景需运行 `design/tools/export-backgrounds.mjs` 重新导出并同步资源。
- 单实例逻辑只应在 release 构建生效（`cfg!(debug_assertions)` 为 false），开发调试必须保持多实例；单实例检查必须在 `storage::load()` 和引擎/托盘初始化之前。
- 测试命令过滤输出：`cargo test --workspace --quiet` 当前本地应为 207 通过；修改后先目标 crate 再 workspace。
- `v0.0.1` Release 已成功且资产已验证（zip 含 exe + README.txt）；后续改动不要破坏 `release.yml` 的测试/打包/发布步骤。
- 音频输出必须继续经 `x-music-audio-host` 单线程处理 cpal 流，不要在 PlaybackEngine 线程直接调用 cpal 默认设备枚举。
