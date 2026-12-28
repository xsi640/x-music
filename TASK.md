# X-MUSIC 开发交接

> 更新时间：2026-12-28（Asia/Shanghai）
>
> 当前状态：HEAD `8f8c73c` 已推送；工作区有未提交的全窗口四主题背景氛围层改动。`cargo check --workspace`、`cargo test --workspace --quiet` 全绿（197 个测试：app 86、core 44、engine 57、i18n 10），`git diff --check` 通过，`cargo fmt --all -- --check` 仍因历史未格式化失败。

## 1. 项目目标与底线

- Windows 优先的现代桌面音乐播放器 X-MUSIC；固定 Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套一等主题：Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono（浅纸白）；颜色/材质/阴影/圆角只能取自 `Theme` 令牌。
- 语言 `zh-Hans-CN` + `en-US`，界面语言与地区格式独立，所有用户可见文案走 `x-music-i18n`。
- 默认窗口 1120×720、最小 960×640；真实断点重排，禁止整页 transform 缩放。
- 本地优先，无演示数据/模拟播放兜底；在线能力通过 Provider 边界接入，UI 不显示 Provider 名称/来源。

## 2. Git 与工作区

- 分支 `main`，跟踪 `origin/main`；最近提交：`8f8c73c docs: condense AGENTS guide`、`1f1211f docs`、`9e93bb7 fix: rename play queue and replace local scan roots`、`e6c5425 fix: repair virtual track scrolling and add themed scrollbars`。
- 未提交改动：`crates/x-music-app/src/components/background.rs`（新）、`app.rs`、`components/{mod,titlebar}.rs`、`theme.rs`、`TASK.md`、`AGENTS.md`。
- 除非用户明确要求，不 commit/push；提交前检查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、临时文件。

## 3. 已完成能力

- **引擎**：本地扫描/进度/取消、元数据/封面/歌词、10 类 16 种音频格式（含 Opus/WavPack/Musepack/Matroska/MP1/MP2，纯 Rust）、CUE/APE 区间播放、Symphonia 解码、cpal 真实输出、crossfade、队列/随机/循环/seek/暂停恢复、Provider 协议与社区多源（网易/QQ/酷狗/酷我，线路回退与健康度）。
- **核心与持久化**：单一 `AppState`（曲库/歌单/队列/最近/收藏/设置）、路径稳定本地 ID、根目录替换重扫与引用清理、schema v1 快照/清洗/版本拒绝、无演示数据清洗、坏文件隔离/原子写/节流保存/退出 flush。
- **应用与界面**：本地扫描/播放/在线搜索/歌词/封面接线、多选/右键/拖放/虚拟列表、统一主题化滚动条（轨道点击/滑块拖动）、播放列表抽屉、七项交互修改（双击播放、合并随机循环、最近页快照刷新等）、托盘/全局媒体键（Windows `windows-sys`）、无障碍焦点与 IME 安全。
- **最近完成**：本地重选文件夹改为“替换根目录后重扫”；新增全窗口 GPU 背景氛围层（Aurora 极光色团/飘带、Neon 落日/透视网格、Vinyl 暖棕柔光、Editorial 浅纸网格/颗粒），并玻璃化标题栏/主卡片/侧栏/播放栏。

## 4. 验证基线

- 自动检查：`cargo check --workspace` 退出 0（仅有既有 dead-code/unused 警告）；`cargo test --workspace --quiet` 197 通过；`cargo test -p x-music-engine --test multiformat -- --nocapture` 10 项通过；`git diff --check` 通过；`cargo fmt --all -- --check` 失败。
- 真实窗口冒烟：四主题背景在 1120×720 可见且文字可读，Aurora 在 960×640/1360×760 仍可见；PrintWindow 采样确认非纯色底；UIA/OCR 确认中文界面可读、响应和空闲 CPU 正常。
- 此前已验证：音乐库/本地音乐虚拟列表滚动完整，主内容/队列滚动条可点击/拖动，播放列表命名与关闭按钮正确，本地根目录替换核心回归通过。

## 5. 已知风险与未完成

- **未人工验收**：完整四主题 × 双语 × 全页面视觉/悬停焦点态、真实封面/歌词/翻译、CUE 区间应用内播放、真实听音（含 crossfade）、在线搜索/播放/下载缓存跨进程重启、托盘菜单/媒体键、IME/读屏、持久化 ACL/异常退出、原生文件夹选择器。
- **技术限制**：Windows SMTC/任务栏缩略图未实现；WavPack DSD 拒绝、Musepack 整文件解码内存风险；在线社区线路可用性与版权合规需评估；约 22 个 dead-code/unused 警告；未全仓 rustfmt。
- **背景实现约束**：必须用 GPU `canvas` 路径/渐变（`components/background.rs`），不要回退到全屏 SVG + `feGaussianBlur/feTurbulence`（resvg 在 UI 线程高耗时导致卡死）。

## 6. 下一步（按优先级）

1. 提交前复核并提交当前背景氛围层改动（用户明确要求时）。
2. Windows 实机验收四主题 × 双语 × 960/1120/1360，修复视觉/布局细节。
3. 本地库/真实播放人工走查：选择文件夹、扫描、封面、歌词、全部格式与 CUE、seek/音量/切歌/crossfade。
4. 在线功能、托盘/媒体键、IME/读屏、跨进程持久化与 ACL 验证。
5. 未经用户同意不做全仓 `cargo fmt`。

## 7. 关键约定与路径

- 单一事实来源：`app.state.library.tracks/playlists/track(id)/local_sources/local_roots`；状态与动作集中在 `app.rs`，组件统一 `render(app, window, cx)`。
- 度量类型为 `LayoutMetrics`，经 `XMusicApp::metrics()`；主题令牌在 `theme.rs`；背景层在 `components/background.rs`。
- 修改前先 `rg -n` 定位再读相关行；组件/按钮复用 `components/mod.rs`；编辑用 `apply_patch`。
- GPUI 新 API 先查本地源码；标题栏保持 `WindowControlArea` + `app_owns_titlebar_drag: true`；`Div::on_click` 不自动聚焦。
- 测试命令输出过滤，优先验证目标 crate，再做 workspace 全量；不删功能、不跳过测试、不吞异常。
