# X-MUSIC 开发交接

> 更新时间：2026-12-22（Asia/Shanghai）
>
> 当前状态：**真实本地引擎已接入主程序，尚未人工验收**。`cargo check --workspace` 与 `cargo test --workspace` 全绿（**129 个测试**：app 67、core 24、engine 28、i18n 10），`git diff --check` 通过；`cargo fmt --all -- --check` 历史基线失败。最近提交 `523bcec feat: add engine crate for local library, lyrics and playback`；当前有未提交的 app/core/i18n 集成改动。仅做过 6 秒启动 smoke（进程未退出、无 stderr），**未做 GUI/交互/听觉验收**。

## 1. 当前任务目标

打造 Windows 优先、世界级视觉与体验的现代桌面音乐播放器 **X-MUSIC**：

- 技术栈固定：Rust 1.100.1 / edition 2024 + GPUI 0.3.0 / `gpui_platform` 0.3.0。
- 四套第一等主题：**Aurora Glass、Neon Pulse、Vinyl Atelier、Editorial Mono**（浅色）。
- 首发语言：**简体中文 `zh-Hans-CN` + English `en-US`**；界面语言与地区格式独立；用户可见文案走 `x-music-i18n`。
- 核心闭环：搜索、歌单管理、播放控制与队列、同步歌词、音乐库/最近/收藏/本地音乐。
- 窗口：默认约 **1120×720**、最小 **960×640**；按断点真实重排，禁止整页 transform 缩放。
- 本地优先：P0 不依赖网络/账号，在线能力后续通过合法 Provider 接入。

## 2. Git 快照与工作区

核对时间：2026-12-22。分支 `main`，跟踪 `origin/main`，HEAD `523bcec`。

```text
最近提交：
  523bcec feat: add engine crate for local library, lyrics and playback
  b1ae44a feat: finish visual review cleanup and dense layouts
  ef62a7c feat: add persistence, accessibility and handoff docs
  9fb51d8 feat: fix app build and polish playback, lyrics and i18n

当前未提交（本地库/真实播放集成）：
  M Cargo.lock
  M crates/x-music-app/Cargo.toml
  M crates/x-music-app/src/app.rs
  M crates/x-music-app/src/components/pages.rs
  M crates/x-music-core/src/lib.rs
  M crates/x-music-core/src/persistence.rs
  M crates/x-music-i18n/src/lib.rs
```

除非用户明确要求，不要 commit/push。提交前检查 `git status` 与 staged diff，勿带 `target/`、`.serena/`、临时文件。

## 3. 已完成的工作

### 3.1 产品与设计资产

- `docs/functional-design.md`、`docs/internationalization.md`、`docs/competitive-benchmark.md`、`design/` 概念稿与研究资产均已跟踪。

### 3.2 引擎 crate：`x-music-engine`（提交 `523bcec`）

- `library.rs`：本地目录递归扫描、lofty 元数据/内嵌封面/内嵌或同目录歌词读取、按路径稳定 ID、曲库合并/搜索/排序/缺损清理/JSON 存取；支持 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf。
- `lyrics.rs`：LRC 解析、时间戳归一化、同步/翻译与纯文本歌词处理。
- `playback/`：symphonia 解码、cpal 真实音频输出、音量/暂停/恢复/停止/seek、队列、顺序/随机/单曲循环/列表循环、上一首/下一首、后台线程与有界事件通道、`PlayerSnapshot`/`PlayerEvent`。
- 28 个单测通过，其中包含真实 WAV 经输出设备播放到结束的端到端测试（无声卡环境跳过）。

### 3.3 领域层、持久化、无障碍与视觉基线

- `x-music-core`：`Track`/`Playlist`/`PlaybackSession`/`AppState`；本轮新增 `LocalSource`、`Library.local_roots/local_sources/source_path()`、稳定本地曲目 ID、`sync_local_tracks()`（保留 liked/added_days_ago/歌单引用、移除失效曲目、重映射播放队列）与 `AudioFormat` 九种格式及 `ALL`；24 个单测。
- `persistence.rs`：schema v1 快照、恢复清洗、未知版本拒绝；清洗本地根与来源、把仍被引用的本地曲目标记 `local = true`；跨进程磁盘实测仍未做。
- `x-music-app/storage.rs`：坏文件隔离、原子替换、Windows 锁重试、1000ms 节流保存、失败重试、退出 flush。
- 无障碍/焦点键盘：稳定 `FocusKey`/`FocusRegistry`、`AccessibleControl`、模态焦点陷阱与归还、队列关闭焦点归还、队列/候选列表方向键/Home/End + `scroll_to_item`、Space 原始兜底、TextInput UTF-16/IME/选区修复。
- 四主题、`text_tertiary` 对比度单测、响应式 `dense_height`/`default_lyrics_open`、视觉审查清理（网格/卡片/表格/旧共享组件）。

### 3.4 本轮：真实本地库与播放接入主程序（未提交）

- `app.rs` 新增 `PlaybackEngine`、后台扫描线程（`std::thread` + `mpsc`）、启动时按持久化 `local_roots` 自动扫描、`choose_local_folder()` 调用 GPUI 原生 `prompt_for_paths` 多选文件夹、`start_local_scan()`/`poll_scan_results()`、引擎曲目/歌词/封面/格式映射、`apply_playback_to_engine()`/`seek_playback_engine()`、`tick_playback()` 处理引擎事件并同步真实进度。
- 真实曲目播放/暂停/上一首/下一首/seek/音量走引擎；演示曲目（无本地路径）继续走原 250ms 模拟逻辑，作为无本地库时的演示兜底。
- 引擎 `TrackEnded` 驱动自动下一首（遵守整曲循环/单曲循环/随机）；`PlayerEvent::Error` 停止播放并显示本地化 Toast；播放中保留核心队列/历史/收藏/歌单逻辑。
- 本地扫描完成后同步到核心曲库并持久化 `local_roots/local_sources`；若当前播放曲目被移除则停止或按队列重映射。
- `pages.rs`：Library/Local 四处导入/扫描按钮由原演示 Toast 改为真实文件夹选择；Library/Local 头部与 Local 存储卡显示“演示数据/已同步/正在扫描”状态；Local 格式统计改为动态九格式。
- `i18n` 新增扫描开始/完成/失败/选择失败/播放错误文案，更新设置数据描述。
- 已知限制：引擎读取的内嵌封面字节尚未在 UI 渲染（当前使用按路径确定性的主题封面）；本地曲目与演示曲目在 Library/Local 共存；尚未做文件夹选择器、真实播放与重启恢复的人工验证。

### 3.5 其余功能现状

- 搜索、歌单创建/加入、最近/收藏/队列、歌词面板、设置页、持久化自动保存均已实现。
- 在线搜索/流媒体 Provider、列表虚拟化、多选、右键菜单、拖放排序、批量操作未实现。
- `reduce_motion`、`crossfade` 仅持久化并标 Coming Soon。

## 4. 尚未完成的工作

### 4.1 本地播放验收与补齐

- 真实 Windows GUI 手测：点击 Library/Local 导入按钮选择文件夹、扫描大目录、真实曲目点击播放、暂停/恢复、seek、音量、上一首/下一首、随机/循环、播完自动下一首、手动删文件后重新扫描、缺失文件错误 Toast。
- 验证扫描目录重启恢复：`local_roots`/`local_sources` 持久化后重启应用自动重扫并匹配原 `TrackId`、liked 与歌单引用。
- 封面：把引擎读取的封面字节接入 GPUI 图片/纹理缓存；当前只是主题化确定性封面。
- 本地曲目与演示曲目共存的产品策略待确认（是否在首次扫描成功后隐藏演示数据）。
- 歌词：确认 LRC 同步/翻译/纯文本映射在 UI 高亮、点击 seek、翻译开关中表现正确。

### 4.2 验收与功能缺口

- **Windows GUI 实机验收**：四主题 × 双语 × 三断点（960×640、1120×720、≥1360）、字体回退、高 DPI、滚动、hover/pressed/focus/disabled、标题栏按钮/拖动、Compact 歌词抽屉、模态/Toast/内联新建均未人工检查。
- **人工键盘/IME/读屏验收**：真实中文 IME、AccessKit 输出、Tab 顺序、模态陷阱与归还、Space 兜底优先级均未验证。
- **持久化端到端**：真实 Windows 跨进程重启、退出 flush、坏文件隔离、只读 ACL/锁冲突、异常退出 `.tmp` 均未实测。
- **产品/视觉债务**：Library 缺“所有歌单”集合路由；Toast 无 `ToastKind`/失败重试；禁用态主要靠 opacity；截断标题缺 Tooltip；CJK 回退与等宽/tabular 数字策略未系统化。
- **工程整理**：`cargo fmt --all -- --check` 失败；残余 dead-code/unused 警告；未新增统一格式。

## 5. 修改过的主要文件（本轮集成重点）

| 路径 | 修改目的 | 状态 |
| --- | --- | --- |
| `crates/x-music-engine/src/**` | 新增本地库/歌词/解码输出引擎 | 已提交 `523bcec`，28 测试通过 |
| `crates/x-music-core/src/lib.rs` | `AudioFormat` 九格式、`LocalSource`、本地同步与队列重映射 | 24 测试通过 |
| `crates/x-music-core/src/persistence.rs` | 本地根/来源清洗与恢复测试 | 24 测试通过 |
| `crates/x-music-app/Cargo.toml`、`Cargo.lock` | app 引入 `x-music-engine` | 编译通过 |
| `crates/x-music-app/src/app.rs` | 引擎生命周期、文件夹选择、后台扫描、真实播放/事件/进度同步 | 编译通过；仅启动 smoke |
| `crates/x-music-app/src/components/pages.rs` | 导入/扫描按钮接文件夹选择器、同步/扫描徽标、九格式统计 | 编译通过；未手测 |
| `crates/x-music-i18n/src/lib.rs` | 扫描与播放错误文案、设置数据描述 | 10 测试通过 |
| `crates/x-music-app/src/{theme,responsive,a11y,storage,text_input}.rs`、`components/*.rs` | 既有主题/响应式/无障碍/持久化/界面实现 | 见 AGENTS.md 与历史提交 |

## 6. 当前实现思路和重要技术决策

1. **核心状态单一事实来源 + 引擎旁路驱动。** 队列、历史、收藏、歌单、持久化都留在 `x-music-core`/`XMusicApp`；`PlaybackEngine` 只负责真实音频输出与事件。真实曲目以 `Library.local_sources` 的路径映射到 `TrackId`；无 `source_path` 的演示曲目继续模拟播放，保证演示兜底。
2. **本地同步按路径稳定 ID。** 扫描线程产出 `(path, Track)`，核心用路径生成稳定 `TrackId` 并保留用户态字段（liked/added_days_ago/歌单引用），删除源时同时清理本地来源并重映射播放队列。`local_roots`/`local_sources` 持久化。
3. **不阻塞 UI 线程。** 扫描在线程池线程中运行，只通过 `mpsc` 回传 `ScanOutcome`；GPUI `tick` 每 250ms 轮询扫描结果和引擎事件，避免阻塞渲染。
4. **原生文件夹选择器。** 使用 GPUI `App::prompt_for_paths(PathPromptOptions { directories: true, multiple: true, files: false, .. })`；Windows 后端已核对支持，无需新增依赖。
5. **持久化严格分层。** core 纯数据清洗，`storage.rs` 负责磁盘原子写/隔离/锁重试/节流，`app.rs` 只接线。
6. **无障碍/焦点/响应式/主题纪律** 沿用既有决策：稳定业务 FocusKey、模态焦点陷阱与归还、真实断点重排、四主题令牌化、所有用户文案走 i18n。
7. **已核实的 GPUI 限制。** `Div::on_click` 不自动聚焦；无 live-region/aria_disabled 等便捷 API；Windows 标题栏继续用 `WindowControlArea::{Drag,Min,Max,Close}` 与 `app_owns_titlebar_drag`；不要回退到未验证的窗口 API。
8. **编辑纪律。** 不引入未说明的新依赖；不删功能/跳过测试/吞异常变绿；不修改无关内容；用户未要求不 commit/push。

## 7. 已知问题、错误和风险

- **构建状态**：`cargo check --workspace`、`cargo test --workspace`（129 通过）、`git diff --check` 通过；`cargo build -p x-music-app` 成功（19 个既有 dead-code/unused 警告）；`cargo fmt --all -- --check` 失败。
- **集成验证有限**：仅用 `Start-Process target/debug/x-music-app.exe` 启动等待 6 秒，`EXITED_DURING_SMOKE=False`、stdout/stderr 空，随后关闭；未点击任何 UI、未选择文件夹、未实际播放音频。真实播放链路的 `plays_generated_wav...` 引擎测试通过，但应用内 cpal 输出/Windows 设备切换/独占/声音结果未人工确认。
- **本地曲库风险**：自动重扫在启动时执行，大目录可能长时间占用扫描线程；扫描只通过 `tick` 轮询结果，无进度百分比/取消；失效文件清洗依赖引擎错误处理；封面字节未渲染；演示数据与本地曲目混合展示。
- **引擎线程/退出**：`on_app_quit` 先 `engine.shutdown()` 再 `persistence.flush()`；若异常退出可能遗留扫描线程/播放线程，未人工验证。若 `PlaybackEngine::new()` 失败，应用降级为仅模拟播放，且没有向用户展示音频设备不可用原因。
- **UI/无障碍/持久化风险** 同前：未做四主题双语三断点实机验收、IME/读屏未验证、真实磁盘/重启未验证。
- **工作区风险**：当前 7 个文件未提交；除非用户明确要求，不 commit/push。不要把 `target/`、`.serena/`、日志或临时文件带入提交。

## 8. 下一步（按优先级）

1. **完成本地播放闭环的 Windows 实机验收与修复**：选择真实音乐文件夹扫描，验证曲目元数据/格式/歌词/封面占位、播放/暂停/seek/音量/切歌/随机/循环/自动下一首、错误 Toast；修复发现的问题。
2. **验证重启恢复**：退出并重启应用，确认 `local_roots/local_sources`、liked/歌单引用、队列与设置恢复；检查坏文件隔离与退出 flush。
3. **接入真实封面显示**（若产品需要）：把引擎封面字节缓存为 GPUI 纹理/图片，替换确定性主题封面；同时确认演示曲目与本地曲目的展示策略。
4. **GUI 视觉与双语/主题/断点验收**（§4.2）：截图检查四主题、双语、三断点、字体回退、焦点/hover/disabled 状态。
5. **键盘/IME/读屏验收**：走通 Tab、Enter/Space、Esc、Ctrl+Enter、全局快捷键、真实中文 IME 与 AccessKit 输出。
6. **后续功能**：在线 Provider 与歌词/流媒体能力降级、缺失文件错误态、列表虚拟化/多选/拖放/右键、Windows 媒体键/托盘；`cargo fmt` 全仓整理仅在用户同意后做。
7. **提交与交接**：只有用户明确要求时检查 staged diff 后 commit/push。

## 9. 继续工作时需要注意的上下文

- **用户预期**：高审美标准、世界级现代桌面音乐播放器；拒绝模板感与“能编译就算完成”；四套主题第一等公民，Editorial Mono 不得照搬暗色玻璃；默认 1120×720、最小 960×640，禁止缩放糊弄。
- **环境与仓库**：Windows + PowerShell，Rust 1.100.1 / edition 2024，GPUI 0.3.0；分支 `main` 跟踪 `origin/main`，HEAD `523bcec`；当前工作区有未提交集成改动。
- **权威顺序**：用户最新指令 > 更深层目录 `AGENTS.md`（当前无）> 根 `AGENTS.md` > `TASK.md` 快照 > 历史文档/设计稿。
- **常用数据路径**：`app.state.library.tracks`、`app.state.library.playlists`、`app.state.library.track(id)`、`app.state.library.local_sources`、`app.state.library.local_roots`；度量类型 `LayoutMetrics`，统一用 `app.metrics()`；不要写不存在的 `app.state.tracks`/`app.track(id)`，不要另造 `ResponsiveMetrics` 或重复实现 `metrics()`。
- **重点保护**：`main.rs` 透明标题栏与 `WindowControlArea`；`text_input.rs` UTF-16/IME/选区安全；`app.rs` 的引擎生命周期/扫描线程/持久化/模态焦点/快捷键守卫；`player_dock.rs` 的 seek/volume 焦点与 `volume_dragging`；`components/mod.rs` 的 `AccessibleControl` 与共享辅助签名。
- **并行协作**：若启用 worker，必须给出互斥文件写集；共享文件（`app.rs`、`components/mod.rs`、`pages.rs`、`i18n/src/lib.rs`）一次只允许一个写者；主 Agent 必须审查 diff 并复跑 workspace 验证。当前无运行中的 worker。
- **验证命令**：`cargo check --workspace`、`cargo test --workspace --quiet`、`git diff --check`、`cargo fmt --all -- --check`（当前失败，仅记录）、`cargo run -p x-music-app`（尚未人工操作）。
- **编辑与纪律**：使用 `apply_patch`；不修无关 bug；不做未要求的大重构；不引入未经说明的新依赖；文档/设计资产不要删；不得用注释测试、空实现或吞异常换取变绿；除非用户明确要求，不 commit/push/建分支/开 PR。

## 10. 未验证代码清单（明确标注）

- [ ] **本地文件夹扫描 UI 全链路**：点击 Library/Local 导入/扫描按钮、原生文件夹选择器、目录权限拒绝、空目录、大目录、重复目录、扫描中重复点击、扫描完成 Toast 与 Issues 数量；本轮未人工点击。
- [ ] **真实音频播放**：引擎单测已验证真实 WAV 输出；但应用内通过 UI 播放本地 Flac/Mp3/Wav/Ogg/Aac/M4a/Aiff/Caf、暂停/恢复、seek、音量、上一首/下一首、随机/循环、播完自动下一首未人工验证。
- [ ] **本地同步与持久化恢复**：扫描结果合并、liked/歌单引用保留、删除文件后清理、当前曲被移除时队列重映射、`local_roots/local_sources` 重启恢复均仅有单测/静态验证。
- [ ] **封面与歌词**：真实内嵌封面尚未显示；同步/翻译/纯文本歌词映射未在 UI 人工走查。
- [ ] **四主题 × 双语 × 三断点真实渲染**：960×640 / 1120×720 / ≥1360、Sora/CJK 回退、高 DPI、长文案、等宽数字、浅色主题阴影边框、hover/pressed/focus/disabled 未人工检查。
- [ ] **标题栏与原生窗口**：透明标题栏拖动、最小化/最大化/关闭、前进后退禁用态未验收。
- [ ] **焦点与键盘链路**：Tab/Shift+Tab、模态陷阱/归还、队列关闭 next-frame 归还、队列/候选方向键/Home/End + `scroll_to_item`、Enter/Space 激活、全局快捷键与 Space 兜底优先级未实机验证。
- [ ] **IME 与读屏**：真实中文 IME 组合/候选/提交/取消、AccessKit 在 Windows 的角色/名称/状态输出、Toast live 播报未验证。
- [ ] **持久化真实磁盘行为**：`%APPDATA%\X-MUSIC\state.json` 加载/保存、节流与失败重试、`on_app_quit` flush、跨进程重启、坏 UTF-8/JSON 隔离、只读 ACL/锁冲突、异常退出 `.tmp` 未实测。
- [ ] **非功能性预留**：`reduce_motion`、`crossfade` 仅持久化并显示占位；列表虚拟化、多选、右键、拖放、批量操作、在线 Provider 未实现。

## 11. 本次复核记录

复核时间 2026-12-22：分支 `main` / HEAD `523bcec`；`cargo test --workspace` 通过 **129** 个测试（app 67、core 24、engine 28、i18n 10）；`cargo check --workspace` 退出 0；`git diff --check` 退出 0；`cargo build -p x-music-app` 成功（19 个既有警告）；GUI 启动 smoke 6 秒未退出、stdout/stderr 为空；未做 GUI 操作、未选择文件夹、未人工听音、未全仓格式化、未 commit/push。下一个会话先核对 `git status` / `git diff` 与本记录，再从 §8 优先级继续。
