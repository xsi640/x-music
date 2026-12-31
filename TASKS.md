# X-MUSIC 交接文档（TASK.md）

> 更新时间：2026-12-31  
> 当前分支：`main`  
> 最新提交：`94936a5 feat: complete cross-platform media controls and release pipeline`  
> 当前代码基线：`cargo test --workspace --quiet` 219 项通过；`git diff --check` 通过

## 1. 当前任务目标

将 X-MUSIC 从 Windows 为主的版本推进为 **Windows / macOS / Linux 全平台产品级桌面音乐播放器**，核心目标对应 `docs/TASKS.md`：

- 完成 macOS 原生外观与系统集成（菜单、交通灯、拖拽、状态栏、Now Playing/媒体键、图标、签名/公证准备）。
- 完成 Linux 系统集成（StatusNotifierItem 托盘、MPRIS 媒体控制）。
- 将 Linux / macOS 构建产物接入正式 Release 工作流，支持 Windows / macOS 可选签名，生成 DMG 与统一校验和。
- 尽可能完成可自动化部分；真实机器人工验收、外部签名证书/Apple 凭据属于需要人工环境/密钥的事项。

当前工作已暂停，等待下一台机器继续。

## 2. 已完成的工作

### 已提交并推送（最新提交 `94936a5`）

- **在线源治理与缓存策略**
  - 停用酷我（`kw`）源；在线搜索只聚合网易云 / QQ / 酷狗；已保存酷我歌曲改匹配其他来源。
  - 拒绝 30/60 秒预览片段（JSON 时长 + 音频探测）。
  - 在线歌曲在播放、添加到歌单、喜欢/收藏时自动下载；已收藏/歌单内在线歌曲启动时自动补下载；后台下载并发上限 2。
- **文档**
  - 重写全平台产品级 `README.md`（Windows / macOS / Linux）。
  - 新增 `docs/TASKS.md` 并加入 `docs/README.md` 入口。
- **macOS 首轮外观**
  - 原生应用菜单与 Cmd 快捷键；隐藏右上角 Windows 风格窗口按钮；左侧预留交通灯区域；标题栏拖拽。
  - 补充跨平台字体回退（PingFang SC / Hiragino Sans GB / SF Pro Text / Songti SC / SF Mono / Menlo 等）。
- **本轮跨平台系统集成**
  - `system.rs` 增加 macOS 后端：
    - 原生 `NSStatusItem` 状态栏图标（SF Symbol `music.note`）、原生菜单（播放/暂停、上一曲、下一曲、随机、显示、退出）。
    - `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter` 接入 Now Playing 信息与媒体键命令（Play/Pause/TogglePlayPause/Next/Previous/Stop）。
    - 使用原始 Objective-C runtime FFI，无新增 macOS 第三方依赖。
  - `system.rs` 增加 Linux 后端：
    - MPRIS D-Bus 服务 `org.mpris.MediaPlayer2.xmusic`（父接口 + Player 接口、属性、信号、Play/Pause/PlayPause/Stop/Next/Previous/Shuffle/Volume 控制）。
    - `ksni 0.4` StatusNotifierItem 托盘（图标、tooltip、菜单，`assume_sni_available(true)` 以适配无托盘宿主环境）。
  - `TrayState` 增加曲目元数据字段（标题/艺人/专辑/track id/时长/进度/音量）供 macOS Now Playing 与 Linux MPRIS 使用。
  - `SystemCommand` 增加 `Play`、`Pause`、`SetVolumeMilli`。
  - 标题栏 macOS 双击缩放；增加 `ToggleFullscreen` 动作（F11 全局绑定，macOS `Cmd+Ctrl+F` 与应用菜单 Window → Enter Full Screen）；macOS 交通灯位置设为 `(14, 20)`。
  - macOS 系统信息 `packaging/macos/Info.plist` 补充 Bundle 元数据（分类、最低版本、多实例禁用、NSPrincipalClass 等）。
  - 新增 1024px 应用图标 `packaging/macos/app-icon-1024.png` 与完整 `packaging/macos/AppIcon.iconset/`，生成脚本为 `design/tools/generate-app-icon.ps1`。
- **CI / Release**
  - `.github/workflows/cross-platform.yml` 增加 `push main` 触发（同时保留 tag / workflow_dispatch），macOS 图标改用 `AppIcon.iconset` 生成 ICNS。
  - `.github/workflows/release.yml` 重写为三平台构建 + 统一发布：
    - Windows：构建、可选代码签名（`WINDOWS_CERT_PFX_BASE64` + `WINDOWS_CERT_PASSWORD`）、zip/exe。
    - Linux：构建、tar.gz（含 README、desktop、图标）、MPRIS/托盘/手动更新说明。
    - macOS：Universal 构建、可选 Developer ID 签名、可选 Notarization + stapler、zip + DMG。
    - publish job：汇总所有产物、生成统一 `SHA256SUMS.txt`、双语发布说明并发布 GitHub Release。

### CI 实际结果（本轮提交 `94936a5`）

- GitHub Actions run：`52931984845`（Cross-platform Build）
  - **build-linux：✅ completed success**
    - 安装依赖、`cargo test --workspace --quiet`、release 构建、Linux tar.gz 打包、上传产物全部成功。
  - **build-macos：所有实质步骤均已 success**
    - macOS 测试通过、x86_64 + aarch64 Universal release 构建成功、`.app` / iconset/ICNS 打包成功、artifact 上传成功；交接时仅剩 Rust cache 后置步骤处于 in_progress，等待其最终结论即可。
- Windows 本机：`cargo check --workspace` 通过；`cargo test --workspace --quiet` 219 项通过。

## 3. 尚未完成的工作

以下事项尚未完成或尚未在真实环境验证：

1. **CI 收尾与产物核对**
   - 确认 run `52931984845` 最终 conclusion 为 success。
   - 下载并核对 Linux / macOS CI artifact 内容（文件是否齐全、可执行权限、ICNS、`.app` 结构、tar.gz 内容）。
2. **文档同步**
   - `docs/TASKS.md` 尚未更新本轮已完成项：macOS 状态栏/Now Playing、Linux MPRIS/托盘、1024 图标/iconset、三平台 Release 工作流等仍是旧状态。
   - `README.md` 平台矩阵/已知限制仍写着 MPRIS/托盘/状态栏待完善；需更新为“已实现（待真机验收）”，并补充可选签名 secrets、Linux/macOS 手动更新说明。
3. **macOS 真机验收**
   - 交通灯位置与标题栏留白、拖拽、双击缩放、全屏、原生菜单项与 Cmd 快捷键实际行为。
   - 状态栏图标/菜单、Now Playing 显示、媒体键（尤其 Play/Pause/Toggle 是否重复触发）。
4. **Linux 真机验收**
   - MPRIS 在真实 D-Bus 会话中的行为（`playerctl` / GNOME/KDE 媒体控件、属性更新信号、Seek/SetPosition 返回 NotSupported）。
   - StatusNotifierItem：KDE/带 AppIndicator 扩展的 GNOME 是否显示菜单/图标；无托盘环境的降级情况。
   - X11 / Wayland、音频输出、文件选择、IME、中文显示。
5. **签名与发布验证**
   - Windows 代码签名步骤未实际执行（缺证书 secrets；需验证 signtool 路径与参数）。
   - macOS Developer ID 签名 / Notarization / stapler 步骤未实际执行（缺 Apple 凭据；需验证 secrets 与 notarytool）。
   - 新的三平台 `Release` 工作流未跑过完整 tag/dispatch 发布流程；需要在测试 tag（如预发布 tag）验证 Linux/macOS job、DMG、统一 `SHA256SUMS.txt` 和发布说明。
6. **人工功能验收清单**（`docs/TASKS.md` 中未勾选）
   - 960×640 / 1120×720 / ≥1360 布局；四主题 × 中英文；滚动/焦点/弹窗/歌词/队列/多选/拖放/IME/托盘/媒体键；在线缓存重启、播放失败自动跳过、预览片段拒绝。
7. **非 Windows 自动更新**
   - 当前明确为手动更新（代码 `update_checks_enabled` 仍仅 Windows 启用）；`docs/TASKS.md` 可按“明确先手动更新”结项，但应在根 README 中明确说明。

## 4. 修改过的主要文件及修改目的

| 文件 | 修改目的 |
| --- | --- |
| `crates/x-music-app/src/system.rs` | 新增 macOS 状态栏/Now Playing/媒体键（原始 ObjC + MediaPlayer FFI）与 Linux MPRIS（zbus 5）+ StatusNotifierItem 托盘（ksni 0.4）；扩展 `TrayState` 与 `SystemCommand` |
| `crates/x-music-app/Cargo.toml` / `Cargo.lock` | Linux 目标新增 `ksni 0.4`（`blocking` feature）与 `zbus 5.19` |
| `crates/x-music-app/src/app.rs` | 发送扩展后的 TrayState 元数据；处理 `Play`/`Pause`/`SetVolumeMilli`；新增 `ToggleFullscreen` 动作；此前在线自动缓存逻辑 |
| `crates/x-music-app/src/main.rs` | 全局 F11 / macOS Cmd+Ctrl+F 全屏绑定；macOS 菜单加入 Enter Full Screen；交通灯位置设置；`ToggleFullscreen` 导入 |
| `crates/x-music-app/src/components/titlebar.rs` | macOS 标题栏双击缩放、单击开始窗口拖动 |
| `packaging/macos/Info.plist` | Bundle 分类、最低系统版本、多实例禁用、NSPrincipalClass 等元数据 |
| `packaging/macos/app-icon-1024.png`、`packaging/macos/AppIcon.iconset/*` | 1024px 应用图标与完整 iconset |
| `design/tools/generate-app-icon.ps1` | 可复现生成 1024px 图标和 iconset 的脚本 |
| `.github/workflows/cross-platform.yml` | main push 触发三平台 CI；macOS 使用预生成 iconset 生成 ICNS |
| `.github/workflows/release.yml` | 三平台发布工作流、可选 Windows/macOS 签名与公证、DMG、统一校验和与发布说明 |
| `docs/TASKS.md` | 任务跟踪（本轮新完成项尚未同步） |
| `README.md` | 此前已重写为全平台产品文档（本轮集成结果尚未同步） |

## 5. 当前实现思路和重要技术决策

- **macOS 使用原始 Objective-C runtime FFI**：避免额外绑定 crates 与 C 依赖；通过 `objc_msgSend` 类型化函数指针调用 `NSStatusBar`、`NSStatusItem`、`NSMenu`、`MPNowPlayingInfoCenter`、`MPRemoteCommandCenter`；用动态类 `XMusicSystemTarget` 承接菜单和媒体命令回调，经全局 `Mutex<Option<Sender<SystemCommand>>>` 发回 GPUI 主线程。
- **Linux MPRIS 使用 zbus 5 blocking API**：创建固定服务名 `org.mpris.MediaPlayer2.xmusic`，路径 `/org/mpris/MediaPlayer2` 同时注册 `org.mpris.MediaPlayer2` 与 `org.mpris.MediaPlayer2.Player`；状态更新通过 `InterfaceRef::get_mut()` 修改字段并发出属性变化信号；Position/进度不主动发送信号，避免高频 D-Bus 流量。
- **Linux 托盘使用 ksni 0.4 blocking + tokio**：直接实现 SNI/DBusMenu，避免 libappindicator 原生依赖；托盘图标在运行时用 `image` 从内嵌 128px PNG 生成 22/32/64 尺寸并转为 ARGB32 network byte order。
- **非 Windows 更新策略**：本阶段明确为手动下载更新，不伪造自动更新能力；Linux 打包 README 已说明。
- **Release 流水线**：三平台分别构建上传 artifact，由 ubuntu publish job 汇总并计算统一校验和；签名/公证全部基于 secrets 存在时可跳过，不阻塞无密钥的预览构建。
- **macOS 图标**：使用 PowerShell/System.Drawing 矢量式重绘 1024px 图标并缩放生成完整 iconset，保证无模糊放大。

## 6. 已知问题、错误和风险

- **未在真实 macOS / Linux 桌面运行过新系统集成代码**：当前仅通过 Linux CI 实际构建/测试与 macOS CI 编译/测试/打包；状态栏、菜单、媒体键、MPRIS、托盘运行时行为未经人工冒烟。
- **macOS 媒体命令重复触发风险**：MPRemoteCommandCenter 同时注册了 play/pause/togglePlayPauseCommand 等，真实系统下需确认不会一次按键触发两次；Raw ObjC FFI 的 selector/签名与 `msgSend` 返回类型需在真机确认。
- **macOS 状态栏按钮 `setToolTip:` / NSStatusItem `setMenu:`**：已编译，但真机显示与交互待确认；App 菜单项实际动作分发待确认。
- **Linux MPRIS**：`Seek` / `SetPosition` 返回 `NotSupported`，`CanSeek=false`；`LoopStatus` 设为只读/无操作；`Shuffle` 设置为切换命令，部分客户端可能期望直接设置而非 toggle。
- **Linux `ksni` 依赖 tokio 运行时**（默认 feature），增加一定二进制体积；可后续评估 `zruntime`/feature 精简。
- **签名/公证流程完全未执行**：secrets 名称与步骤仅写入 workflow，需真实凭据验证；Windows signtool 路径在 Windows runner 上待验证。
- **Release 工作流未实际运行**：三平台 release.yml 可能还有 YAML/heredoc/action 细节需测试 tag 验证。
- **Linux/macOS 单实例**：Unix 单实例目前检测已有 socket 后直接退出，尚未实现像 Windows 一样激活/前置已有窗口。
- **文档滞后**：`docs/TASKS.md` 与 `README.md` 未同步本轮新完成项。
- **未验证的代码**：`crates/x-music-app/src/system.rs` 的 macOS/Linux 运行时路径、`.github/workflows/release.yml` 全流程、可选签名/公证分支均为“仅编译/写就、未实测”；`main.rs` 中 macOS 菜单代码通过 CI 编译但未真机点击验证。
- **性能/体积**：新增 zbus 5 + ksni 0.4/tokio 仅 Linux 目标；macOS 无新增 crate；后续可在 Linux 上评估 release 二进制大小与启动时间。

## 7. 下一步应该做什么（按优先级）

1. **确认 CI run `52931984845` 最终成功**，访问 Actions artifact 下载并检查 Linux tar.gz / macOS zip 内容；确认 `Icon.icns`、`.app/Contents/Info.plist`、可执行权限。
2. **更新 `docs/TASKS.md` 与 `README.md`**，同步本轮已完成项、签名 secrets 配置说明、Linux/macOS 手动更新策略，以及仍需真机/凭据的事项。
3. **在真实 macOS / Linux 上做最小冒烟测试**：
   - macOS：启动 `.app`，检查状态栏图标/菜单、标题栏交通灯/拖拽/双击缩放/全屏、菜单项、Cmd 快捷键、Now Playing 与媒体键。
   - Linux：启动 tar.gz 版本，使用 `playerctl` 检查 MPRIS；在 KDE/带 AppIndicator 扩展的 GNOME 检查托盘菜单；确认无 D-Bus/无托盘宿主时不影响应用启动。
4. **验证 Release 工作流**：用预发布 tag 或 workflow_dispatch 运行一次，确认三平台 artifact 汇总、DMG 生成、统一 `SHA256SUMS.txt` 与发布说明正确；如需要可先不公开正式 latest。
5. **配置并验证签名/公证 secrets**：Windows PFX 签名；macOS Developer ID 证书导入、codesign、notarytool + stapler；无 secrets 时确认 ad-hoc/unsigned 降级路径仍可用。
6. **完成人工功能验收清单**（布局、四主题、双语、IME、滚动/焦点/弹窗/队列/拖放/媒体键等），并更新 `docs/TASKS.md`。
7. 可选改进：Unix 单实例激活已有窗口；评估 `ksni` 使用 `zruntime` 去掉 tokio 默认依赖；为系统集成增加可测试的抽象/纯逻辑测试。

## 8. 继续工作时需要注意的上下文

- 仓库根目录：`D:\develop\github\xsi640\x-music`；远程 `origin` 为 SSH 地址，但此前推送使用 HTTPS：
  `git push https://github.com/xsi640/x-music.git main`。
- 当前工作区业务代码已提交，**除本 `TASK.md` 外应为干净**；不要提交 `target/`、临时 `target/tmp/syscheck`。
- `target/tmp/syscheck` 是用于在 Windows 上类型检查 macOS/Linux `system.rs` 的临时工程（已被 target 忽略），不需要提交。
- GitHub Actions 状态可通过公开 API 查询（当前机器无 `gh` CLI）：
  `https://api.github.com/repos/xsi640/x-music/actions/runs/<run_id>` 与 `/jobs`。
- 新增 secrets 名称：
  - Windows：`WINDOWS_CERT_PFX_BASE64`、`WINDOWS_CERT_PASSWORD`
  - macOS：`MACOS_CERTIFICATE_P12`、`MACOS_CERTIFICATE_PASSWORD`、`MACOS_KEYCHAIN_PASSWORD`、`MACOS_SIGN_IDENTITY`、`MACOS_NOTARY_APPLE_ID`、`MACOS_NOTARY_TEAM_ID`、`MACOS_NOTARY_PASSWORD`
- 本地验证命令：
  - `cargo check --workspace`
  - `cargo test --workspace --quiet`
  - `git diff --check`
  - macOS / Linux 系统模块单独类型检查可重建 `target/tmp/syscheck`（或直接依赖 CI）。
- 交接时 `build-macos` 的最后一步只是 Rust cache 后置上传，所有 build/package/upload-artifact 步骤均已成功；继续前先最终确认整个 run 状态。
- 后续修改文档或代码后记得同步更新 `docs/TASKS.md` 与 `README.md`，避免状态再次失真。
