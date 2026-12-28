# X-MUSIC 开发交接

> 更新时间：2026-12-28（Asia/Shanghai）
>
> 当前状态：四主题背景已改为从设计稿离线导出的 WebP 资源（`crates/x-music-app/assets/backgrounds/`，由 `design/tools/export-backgrounds.mjs` 生成），工作区有未提交改动。`cargo check --workspace`、`cargo test --workspace --quiet` 全绿（197 个测试：app 86、core 44、engine 57、i18n 10），`git diff --check` 通过，`cargo fmt --all -- --check` 仍因历史未格式化失败。

## 1. 项目目标与底线

- Windows 优先的现代桌面音乐播放器 X-MUSIC；固定 Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套一等主题：Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono（浅纸白）；颜色/材质/阴影/圆角只能取自 `Theme` 令牌。
- 语言 `zh-Hans-CN` + `en-US`，界面语言与地区格式独立，所有用户可见文案走 `x-music-i18n`。
- 默认窗口 1120×720、最小 960×640；真实断点重排，禁止整页 transform 缩放。
- 本地优先，无演示数据/模拟播放兜底；在线能力通过 Provider 边界接入，UI 不显示 Provider 名称/来源。

## 2. Git 与工作区

- 分支 `main`，跟踪 `origin/main`；最近提交：`ffe7f92 feat: add full-window themed atmosphere backgrounds`、`8f8c73c docs: condense AGENTS guide`、`1f1211f docs`、`9e93bb7 fix: rename play queue and replace local scan roots`。
- 工作区有未提交主题/背景改动（`background.rs`、`theme.rs`、`assets/backgrounds/*.webp`、`assets/fonts/*.ttf`、`design/tools/export-backgrounds.mjs` 及组件主题化样式）；全窗口背景层在 `crates/x-music-app/src/components/background.rs`，已接入 `app.rs`、`theme.rs`、`titlebar.rs`。
- 除非用户明确要求，不 commit/push；提交前检查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、临时文件。

## 3. 已完成能力

- **引擎**：本地扫描/进度/取消、元数据/封面/歌词、10 类 16 种音频格式（含 Opus/WavPack/Musepack/Matroska/MP1/MP2，纯 Rust）、CUE/APE 区间播放、Symphonia 解码、cpal 真实输出、crossfade、队列/随机/循环/seek/暂停恢复、Provider 协议与社区多源（网易/QQ/酷狗/酷我，线路回退与健康度）。
- **核心与持久化**：单一 `AppState`（曲库/歌单/队列/最近/收藏/设置）、路径稳定本地 ID、根目录替换重扫与引用清理、schema v1 快照/清洗/版本拒绝、无演示数据清洗、坏文件隔离/原子写/节流保存/退出 flush。
- **应用与界面**：本地扫描/播放/在线搜索/歌词/封面接线、多选/右键/拖放/虚拟列表、统一主题化滚动条（轨道点击/滑块拖动）、播放列表抽屉、七项交互修改（双击播放、合并随机循环、最近页快照刷新等）、托盘/全局媒体键（Windows `windows-sys`）、无障碍焦点与 IME 安全。
- **最近完成**：本地重选文件夹改为“替换根目录后重扫”；背景层改为设计稿离线导出资源：四主题 1920×1200 WebP 经 GPUI `img` + `ObjectFit::Cover` 合成，启动前同步预解码当前主题并后台预热其余主题；Aurora/Vinyl 侧栏透明化；Neon/Vinyl 按设计稿补齐字体（Chakra Petch/Share Tech Mono/Manrope/Cormorant Garamond）与主题化标题栏、侧栏编号/分隔线、暗色玻璃表格、渐变按钮/进度条、歌词纸面等文字与材质效果；新增 `.github/workflows/release.yml`，`v*` 标签或手动触发自动测试、构建 Windows 发布包并生成 Release 与说明；发布（release）构建启用单实例互斥量并恢复/前置已有窗口，开发（debug/cargo run）构建保持多实例，release 构建隐藏控制台窗口。

## 4. 验证基线

- 自动检查：`cargo check --workspace` 退出 0（仅有既有 dead-code/unused 警告）；`cargo test --workspace --quiet` 197 通过；`cargo test -p x-music-engine --test multiformat -- --nocapture` 10 项通过；`git diff --check` 通过；`cargo fmt --all -- --check` 失败。
- 真实窗口冒烟：四主题 1120×720 抓图确认背景贴合设计稿且文字可读；Aurora 在 960×640、Neon 在 1360×760 抓图确认 Cover 裁切后主体仍可见。
- 此前已验证：音乐库/本地音乐虚拟列表滚动完整，主内容/队列滚动条可点击/拖动，播放列表命名与关闭按钮正确，本地根目录替换核心回归通过。

## 5. 已知风险与未完成

- **未人工验收**：完整四主题 × 双语 × 全页面视觉/悬停焦点态、真实封面/歌词/翻译、CUE 区间应用内播放、真实听音（含 crossfade）、在线搜索/播放/下载缓存跨进程重启、托盘菜单/媒体键、IME/读屏、持久化 ACL/异常退出、原生文件夹选择器。
- **技术限制**：Windows SMTC/任务栏缩略图未实现；WavPack DSD 拒绝、Musepack 整文件解码内存风险；在线社区线路可用性与版权合规需评估；约 22 个 dead-code/unused 警告；未全仓 rustfmt。
- **背景实现约束**：四主题使用离线导出 WebP 资源（`design/tools/export-backgrounds.mjs`，1920×1200）经 GPU `img` 合成，启动前同步预解码当前主题；Editorial 结构性规则线用 `canvas` 动态绘制；禁止运行时全屏 SVG + `feGaussianBlur/feTurbulence`（resvg 在 UI 线程高耗时）。修改设计背景后需重新导出资源。

## 6. 下一步（按优先级）

1. 提交前复核并提交当前背景资源改动（用户明确要求时）。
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
