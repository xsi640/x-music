# X-MUSIC 交接文档（TASK.md）

> 更新时间：2026-12-31
> 当前分支：`main`
> 最新验证提交：`bef2511 fix: harden cross-platform system integration and sync docs`（本交接文档更新紧随其后）
> 工作区状态：本轮代码/文档修改已提交并推送；交接文档状态更新工作区干净
> 测试基线：`cargo test --workspace --quiet` 219 项通过；`git diff --check` 通过；Cross-platform Build `52974090059`（`bef2511`）Linux + macOS 全流程 success

## 1. 当前任务目标

将 X-MUSIC 从 Windows 为主的版本推进为 **Windows / macOS / Linux 全平台产品级桌面音乐播放器**，对应 `docs/TASKS.md`：

- macOS 原生外观与系统集成（菜单、交通灯、拖拽、状态栏、Now Playing/媒体键、图标、签名/公证准备）。
- Linux 系统集成（StatusNotifierItem 托盘、MPRIS 媒体控制）。
- Linux / macOS 构建产物接入正式 Release 工作流，支持 Windows / macOS 可选签名，生成 DMG 与统一校验和，并明确非 Windows 手动更新策略。
- 自动可完成的部分已收尾；真实机器人工验收、签名证书/Apple 凭据属于需要人工环境/密钥的事项。

## 2. 已完成的工作

### 已提交并推送（`94936a5` / `297ca9f`）

- **在线源治理与缓存策略**：停用酷我（`kw`）；拒绝 30/60 秒预览片段；在线歌曲自动下载缓存（并发上限 2）与启动补下载。
- **文档**：全平台 README、`docs/TASKS.md`、`docs/README.md` 入口。
- **macOS**：
  - 原生应用菜单与 Cmd 快捷键；隐藏右上角 Windows 风格窗口按钮；交通灯位置 `(14, 20)`；标题栏拖拽与双击缩放；跨平台字体回退。
  - `system.rs` 使用原始 Objective-C runtime FFI 实现 `NSStatusItem` 状态栏菜单与 `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter` Now Playing / 媒体键（无新增 macOS 第三方依赖）。
  - 1024px 应用图标、完整 `packaging/macos/AppIcon.iconset/` 与生成脚本 `design/tools/generate-app-icon.ps1`。
  - `packaging/macos/Info.plist` 补充分类、最低版本、禁用多实例、`NSPrincipalClass` 等。
- **Linux**：
  - MPRIS D-Bus 服务 `org.mpris.MediaPlayer2.xmusic`（zbus 5，父接口 + Player 接口、属性/信号/Play/Pause/PlayPause/Stop/Next/Previous/Shuffle/Volume）。
  - `ksni 0.4` StatusNotifierItem 托盘（图标、tooltip、菜单、`assume_sni_available(true)`）。
- **公共**：`TrayState` 扩展曲目元数据；`SystemCommand` 扩展 `Play`/`Pause`/`SetVolumeMilli`；`ToggleFullscreen`（F11 / macOS Cmd+Ctrl+F / 应用菜单）。
- **CI / Release**：
  - `.github/workflows/cross-platform.yml`：main push / tag / workflow_dispatch 触发三平台测试、构建与打包。
  - `.github/workflows/release.yml`：三平台构建 + 统一发布；Windows 可选签名，macOS Universal + 可选 Developer ID 签名/公证 + zip/DMG，Linux tar.gz，统一 `SHA256SUMS.txt` 与双语发布说明。

### 本轮（`bef2511`，已推送并通过 CI）已完成

- **CI 最终确认与产物核对**
  - Cross-platform Build `52974090059`（`bef2511`）conclusion **success**（Linux + macOS）；此前 `52935712712`（`297ca9f`）与 `52931984845` 亦已成功。
  - 下载核对 Linux artifact：`x-music-v0.1.0-linux-x86_64.tar.gz` 含可执行权限 `x-music-app`（ELF 64-bit x86-64）、`x-music.desktop`、`x-music.png`（128×128 RGBA）、`README.txt`。
  - 下载核对 macOS artifact：`x-music-v0.1.0-macos-universal.zip` 含 `X-MUSIC.app`（Mach-O Universal x86_64 + arm64 可执行文件、`Info.plist` 版本 0.1.0 / `CFBundleIconFile=x-music` / `LSMinimumSystemVersion=12.0`、`Resources/x-music.icns`、`_CodeSignature`）。
- **跨平台代码审查修正**
  - `crates/x-music-app/src/system.rs`：抽出共享 `unix_instance` 模块，macOS / Linux / 其他 Unix 单实例使用同一 Unix socket（Linux 优先 `$XDG_RUNTIME_DIR`），第二个实例连接后发送 `show`，已有实例通过 `take_show_request()` 产生 `SystemCommand::Show` 前置窗口。
  - macOS 媒体命令回调 `on_media_*` 改为返回 `isize`（`MPRemoteCommandHandlerStatus`/`NSInteger`），`ensure_target_class` 为媒体命令注册 `q@:@` type encoding（菜单项保持 `v@:@`）。
  - macOS `Window` 菜单补 `Enter Full Screen`（`ToggleFullscreen`）。
  - Linux MPRIS `set_shuffle` 改为直接设置 `SystemCommand::SetShuffle(bool)`（不再依赖 toggle 旧状态）；`app.rs` 处理 `SetShuffle(bool)` 时仅在状态不一致时切换。
- **文档同步**
  - `docs/TASKS.md`：更新待处理项、已完成项、跨平台清单勾选。
  - `README.md`：更新平台矩阵、自动更新仅 Windows、Linux/macOS 发布下载与手动更新、签名/公证可选说明、已知限制与 CI 产物状态。
  - `docs/development.md`：更新平台目标、工具链、macOS/Linux 系统集成说明、发布流程三平台与 secrets、人工验收清单。
  - 本 `TASKS.md` 交接状态更新。
- **CI 验证**：Cross-platform Build `52974090059`（`bef2511`）conclusion **success**；Linux 与 macOS 均通过 Validate workspace（`cargo test --workspace --quiet`）、release 构建、打包与 artifact 上传。

## 3. 尚未完成的工作

以下事项仍需真实环境 / 凭据 / 完整发布验证：

1. **验证最新改动（已完成）**：Cross-platform Build `52974090059`（`bef2511`）已在 Linux 与 macOS 完成工作区测试、release 构建、打包与上传；本机无 Rust 工具链，仍建议后续配置 Windows CI 或本地复跑。
2. **macOS 真机验收**：交通灯位置/标题栏留白、拖拽、双击缩放、全屏、原生菜单与 Cmd 快捷键、状态栏图标/菜单、Now Playing、媒体键（确认 Play/Pause/Toggle 不重复触发，回调 ABI 生效）。
3. **Linux 真机验收**：MPRIS（`playerctl` / GNOME/KDE 媒体控件、属性更新信号、Shuffle/Volume、Seek/SetPosition 返回 NotSupported）、StatusNotifierItem 托盘（KDE/AppIndicator-GNOME/无托盘环境降级）、X11/Wayland、音频输出、文件选择、IME、中文显示。
4. **签名与发布验证**：配置 `WINDOWS_CERT_PFX_BASE64`/`WINDOWS_CERT_PASSWORD` 验证 signtool；配置 macOS 证书与公证 secrets 验证 Developer ID 签名/notarytool/stapler；用预发布 tag 或 workflow_dispatch 跑通三平台 Release，核对 DMG、Universal zip、tar.gz 与统一 `SHA256SUMS.txt`。
5. **人工功能验收清单**：960×640 / 1120×720 / ≥1360 布局、四主题 × 中英文、滚动/焦点/弹窗/歌词/队列/多选/拖放/IME/托盘/媒体键、在线缓存重启/播放失败跳过/预览片段拒绝。
6. **可选改进**：评估 `ksni` 使用 `zruntime` 去掉 tokio 默认依赖；为系统集成抽象纯逻辑测试；Linux/macOS 后续安全自更新方案。

## 4. 修改过的主要文件及修改目的

| 文件 | 修改目的 |
| --- | --- |
| `crates/x-music-app/src/system.rs` | macOS 状态栏/Now Playing/媒体键；Linux MPRIS+ksni；共享 Unix 单实例激活；`SetShuffle(bool)`；修正 macOS 媒体命令 ABI 与 MPRIS Shuffle |
| `crates/x-music-app/src/app.rs` | 处理 `SetShuffle(bool)`；发送扩展 TrayState 与系统命令 |
| `crates/x-music-app/src/main.rs` | macOS 菜单补 `Window → Enter Full Screen`；全屏快捷键绑定 |
| `crates/x-music-app/src/components/titlebar.rs` | macOS 标题栏双击缩放、窗口拖动 |
| `crates/x-music-app/Cargo.toml` / `Cargo.lock` | Linux 目标新增 `ksni 0.4 (blocking)`、`zbus 5.19` |
| `packaging/macos/Info.plist`、`packaging/macos/app-icon-1024.png`、`packaging/macos/AppIcon.iconset/*`、`design/tools/generate-app-icon.ps1` | macOS Bundle 元数据与 1024px 图标/iconset |
| `.github/workflows/cross-platform.yml`、`.github/workflows/release.yml` | 三平台 CI 与 Release、可选签名/公证、DMG、统一校验和 |
| `docs/TASKS.md`、`README.md`、`docs/development.md`、`TASKS.md` | 任务、平台、发布与交接文档同步 |

## 5. 当前实现思路和重要技术决策

- **macOS 使用原始 Objective-C runtime FFI**：不引入额外 crates/C 依赖；通过 `objc_msgSend` 类型化函数指针调用 `NSStatusBar`/`NSStatusItem`/`NSMenu`/`MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`；动态类 `XMusicSystemTarget` 承接菜单和媒体命令回调，媒体命令返回 `NSInteger` 状态（type encoding `q@:@`），经全局 `Mutex<Option<Sender<SystemCommand>>>` 发回 GPUI 主线程。
- **Linux MPRIS 使用 zbus 5 blocking API**：固定服务名与 `/org/mpris/MediaPlayer2` 路径，状态更新通过 `get_mut()` 修改字段并发属性变化信号；Progress 不主动发信号避免高频 D-Bus 流量；Shuffle setter 明确按目标布尔值发送命令。
- **Linux 托盘使用 ksni 0.4 blocking + tokio**：直接实现 SNI/DBusMenu，避免 libappindicator 原生依赖；运行时从内嵌 128px PNG 生成 22/32/64 图标。
- **Unix 单实例**：共享 Unix socket listener + 原子标志；第二个实例连接 socket 写 `show` 后退出，第一个实例轮询 `take_show_request()` 转为 `SystemCommand::Show` 激活并前置窗口；Linux 优先 `$XDG_RUNTIME_DIR`，其他 Unix 使用临时目录。
- **非 Windows 更新策略**：明确手动下载更新，不伪造自动更新能力；打包说明与文档均已写明。
- **Release 流水线**：三平台分别构建上传 artifact，由 Ubuntu publish job 汇总并生成统一 `SHA256SUMS.txt`；签名/公证基于 secrets 存在时可跳过，不阻塞无密钥预览构建。

## 6. 已知问题、错误和风险

- **本机无 Rust 工具链**：当前机器无 `cargo`/`rustc`/Python；最新代码（`bef2511`）已通过 Cross-platform Build `52974090059` 的 Linux 与 macOS 测试/构建/打包，但 Windows 侧仍缺本地或 CI 复验。
- **真实 macOS/Linux 运行时未验收**：状态栏、原生菜单、Now Playing/媒体键、MPRIS、托盘仅通过 CI 编译/打包；需真机冒烟。
- **macOS 媒体键重复触发风险**：同时注册 play/pause/togglePlayPauseCommand 等，真机需确认单次按键只触发一次。
- **Linux MPRIS**：`Seek`/`SetPosition` 返回 `NotSupported`，`CanSeek=false`，`LoopStatus` 只读/无操作；`ksni` 默认依赖 tokio 增大体积。
- **签名/公证流程未实际执行**：Windows signtool 与 macOS Developer ID/notarization 分支只有无密钥降级路径经过 CI；需真实 secrets 与预发布验证。
- **Release 工作流未实际运行**：三平台 `release.yml` 完整发布流程（尤其 DMG、逐 job artifact 汇总、发布说明）需测试 tag/dispatch 验证。
- **Linux 托盘宿主差异**：无 SNI 宿主（如未装扩展的 GNOME）不显示托盘图标，MPRIS 仍可用。
- **在线接口/性能**：在线源聚合依赖社区接口，可能因上游变更不稳定；新增 zbus/ksni 对 Linux 二进制体积与启动时间影响待评估。

## 7. 下一步应该做什么（按优先级）

1. 在真实 macOS / Linux 上做最小冒烟：
   - macOS：启动 `.app`，检查状态栏图标/菜单、交通灯/拖拽/双击缩放/全屏、菜单项、Cmd 快捷键、Now Playing 与媒体键。
   - Linux：启动 tar.gz 版本，`playerctl` 检查 MPRIS，KDE/AppIndicator-GNOME 检查托盘，确认无 D-Bus/无托盘宿主时启动正常。
2. 用预发布 tag 或 workflow_dispatch 验证 Release 工作流：三平台产物、DMG、统一 `SHA256SUMS.txt` 与发布说明。
3. 配置并验证签名/公证 secrets（Windows PFX；macOS Developer ID 证书、notarytool、stapler），同时确认无 secrets 时 ad-hoc/unsigned 降级路径可用。
4. 完成人工功能验收清单并更新 `docs/TASKS.md`。

## 8. 继续工作时需要注意的上下文

- 仓库根目录：`D:\develop\github\xsi640\x-music`；远程 `origin` 为 SSH，本机可用 `git push origin main`（HTTPS 推送会卡在 credential manager）。
- 当前代码/文档修改已提交并推送（最新代码提交 `bef2511`）；不要提交 `target/`、临时 `target/tmp/syscheck`；按规则不主动 commit/push，除非用户明确要求。
- GitHub Actions 状态可通过公开 API 查询（本机无 `gh` CLI）：`https://api.github.com/repos/xsi640/x-music/actions/runs/<run_id>`；产物可通过公开 workflow run 页面/`nightly.link` 或登录后下载。
- 新增 secrets 名称：
  - Windows：`WINDOWS_CERT_PFX_BASE64`、`WINDOWS_CERT_PASSWORD`
  - macOS：`MACOS_CERTIFICATE_P12`、`MACOS_CERTIFICATE_PASSWORD`、`MACOS_KEYCHAIN_PASSWORD`、`MACOS_SIGN_IDENTITY`、`MACOS_NOTARY_APPLE_ID`、`MACOS_NOTARY_TEAM_ID`、`MACOS_NOTARY_PASSWORD`
- 本地验证命令：`cargo check --workspace`、`cargo test --workspace --quiet`、`git diff --check`、`cargo run -p x-music-app`。
- 后续修改代码或文档后同步更新 `docs/TASKS.md`、`README.md` 与本交接文档。
