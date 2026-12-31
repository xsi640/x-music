# X-MUSIC

**跨平台现代桌面音乐播放器 · 本地优先 · 四套主题 · 中英双语**

> 音乐是主角，界面是乐器，不是装饰品。

X-MUSIC 是一款面向 **Windows、macOS 与 Linux** 的本地优先桌面音乐播放器。它把本地曲库管理、真实音频播放、同步歌词、歌曲播放界面、歌单整理、搜索与可选的在线音乐能力放进一个安静、快速、可高度定制的桌面体验中。

应用基于 **Rust + GPUI** 原生构建，不依赖 Web 运行时，提供四套完整主题、三档真实响应式布局与中英双语界面，并优先保证本地音乐可完全离线使用。

---

## 目录

- [平台支持](#平台支持)
- [主要特性](#主要特性)
- [界面预览](#界面预览)
- [下载与安装](#下载与安装)
- [从源码构建](#从源码构建)
- [键盘快捷键](#键盘快捷键)
- [数据与隐私](#数据与隐私)
- [项目结构](#项目结构)
- [文档与反馈](#文档与反馈)
- [已知限制与路线图](#已知限制与路线图)
- [致谢与许可](#致谢与许可)

---

## 平台支持

| 平台 | 架构 | 当前状态 | 系统集成 |
| --- | --- | --- | --- |
| **Windows 10 / 11** | x64 | 正式发布 | 自动更新、托盘、媒体键、任务栏缩略图快捷按钮 |
| **macOS 12+** | Apple Silicon + Intel（Universal） | 预览构建 | 原生交通灯、应用菜单（含全屏）、Cmd 快捷键、状态栏菜单、Now Playing / 媒体键、单实例激活已有窗口、系统字体回退；真机验收与 Developer ID 签名/公证待完成 |
| **Linux** | x86_64 | 预览构建 | X11 / Wayland（GPUI 后端）、MPRIS 媒体控制、StatusNotifierItem 托盘、单实例激活已有窗口、`xdg-open`；真机验收与发行版打包待完成 |

### 响应式布局

- 默认窗口 **1120 × 720**，最小支持 **960 × 640**。
- 按内容宽度真实重排，不对页面做整体缩放：
  - **Compact**（`< 1120px`）：64px 图标侧栏；
  - **Medium**（`1120–1359px`）：196px 侧栏；
  - **Wide**（`≥ 1360px`）：224px 侧栏。
- 歌词打开时，中央内容区切换为“歌曲播放界面”（封面 + 歌曲信息 + 同步歌词）；播放队列以右侧抽屉呈现。

---

## 主要特性

### 本地曲库，完整管理

- 支持导入一个或多个本地音乐文件夹，扫描可取消、可重新扫描；空库不显示演示数据，不伪造播放状态。
- 支持 FLAC、MP3、AAC/M4A、WAV、AIFF、OGG、Opus、APE、WavPack、Musepack、Matroska、MP1/MP2 等常见格式。
- 自动读取标题、艺人、专辑、年份、流派、封面与歌词；支持 CUE 分轨与整轨镜像播放。
- 音乐库支持三种浏览方式：
  - **全部歌曲**：完整歌曲列表；
  - **歌手**：按歌手聚合，进入查看歌手全部歌曲；
  - **专辑**：按“专辑 + 歌手”聚合，进入查看专辑歌曲。
- 最近播放、已收藏、本地音乐、用户歌单与本地文件来源统一管理。
- 支持单击播放、多选（`Ctrl` / `Shift`）、右键菜单、批量收藏、批量添加到歌单、拖放排序与删除确认。
- 支持删除本地文件（确认后删除磁盘文件并清理曲库/歌单/最近播放/队列引用）；CUE 整轨分轨删除仅从媒体库移除并记忆隐藏状态，不删除镜像与 CUE 文件。

### 歌曲播放界面

- 封面、歌曲名称、艺人、专辑、歌曲信息卡与同步歌词集中在中央“歌曲播放界面”。
- 歌词支持：
  - 本地歌词与内嵌歌词优先；
  - 本地缺失时按标题/艺人/专辑/时长自动匹配在线歌词并缓存到本机；
  - 当前行自动跟随并垂直居中；
  - 点击歌词行跳转播放位置；
  - 鼠标滚轮手动滚动会暂停跟随，点击“跟随歌词”恢复；
  - 翻译显示开关。
- 点击底部播放栏左下角的封面、歌曲名称或歌手区域，可展开/收起歌曲播放界面。
- 播放队列以右侧抽屉展示，支持移除单曲、清空队列与查看当前会话来源。

### 真实音频播放

- 所有播放均经过真实音频解码与 Windows / macOS / Linux 系统音频输出，不存在模拟播放兜底。
- 支持播放、暂停、停止、上一曲、下一曲、进度跳转、音量调节与静音。
- 支持随机播放、列表循环、单曲循环与可配置的交叉淡入淡出。
- 起播、恢复、切歌与跳转使用 20ms 主增益平滑淡入；暂停与停止先淡出再静音，减少爆音与突兀断音。
- 支持鼠标悬停在音量调节条上用滚轮调节音量。
- 音频输出使用独立音频宿主线程管理流生命周期，避免跨线程枚举/释放系统音频设备的问题。

### 搜索与在线音乐

- 搜索是临时模式：输入关键词显示结果，支持顶部搜索框清空、`Esc` 或点击任意导航返回原页面，不污染路由历史和持久化状态。
- 搜索结果支持 **在线 / 本地** 来源切换，默认优先在线来源。
- 在线搜索结果与本地歌曲使用统一歌曲表：支持多选、批量播放/收藏/添加到歌单、右键菜单。
- 在线搜索首批获取较多结果，滚动到列表底部自动加载下一页，自动去重。
- 在线歌曲支持：
  - 边下边播；
  - 手动删除缓存文件后再次播放自动重新下载；
  - 收藏或加入歌单后保留在线来源元数据，重启后仍可播放；
  - 解析失败、下载失败或文件缺失时自动跳过下一首，不卡在错误状态。
- 在线服务默认关闭，可在设置中启用；不要求账号，不把界面绑定到单一平台。
- 缓存管理位于设置中：可查看占用空间、修改目录、恢复默认目录与一键清除在线缓存。

### 四套一等主题

| 主题 | 气质 | 视觉特征 |
| --- | --- | --- |
| **Aurora Glass** | 暗色极光玻璃，沉浸播放 | 深青黑玻璃 + 青绿/紫罗兰/玫红极光 |
| **Neon Pulse** | 高能霓虹与脉冲节奏 | 深紫黑 + 电光青/洋红 |
| **Vinyl Atelier** | 暖调黑胶工坊，编辑式衬线气质 | 胡桃暖黑 + 黄铜金 |
| **Editorial Mono** | 浅色纸刊，理性克制 | 暖纸白 + 墨黑/钴蓝 |

四套主题共享交互语义、快捷键与焦点行为，只替换颜色、材质、阴影、圆角与字体角色；切换主题不会中断播放、输入、焦点或队列。背景按当前主题按需解码缓存，切换主题时释放旧背景以控制内存占用。

### 中英双语与可访问性

- 首发支持简体中文（`zh-Hans-CN`）与英文（`en-US`），界面语言与内容语言相互独立。
- 数字使用美国千分位格式；墙钟时间固定为 12 小时制（AM/PM）；媒体时长保持 `m:ss` / `h:mm:ss`。
- 自绘输入框支持 IME 组合态保护、选区、复制/粘贴/剪切与键盘操作。
- 列表、按钮、菜单、弹窗与滑块提供焦点环、键盘操作与无障碍名称。
- 支持“减少动态效果”偏好：短促的入场、面板与加载动效会遵循系统/应用设置降级。
- macOS 额外提供 `Cmd` 快捷键与原生应用菜单；字体回退覆盖中英文及 macOS / Linux 常见系统字体。

### 本地优先的数据管理

- 曲库、歌单、收藏、最近播放、设置与播放进度自动保存到本地，无账号依赖。
- 状态文件采用原子写入与损坏隔离；未知 schema 版本不会静默覆盖。
- 危险操作（删除本地文件、删除歌单、清空在线缓存等）统一使用确认弹窗，并支持键盘焦点陷阱与焦点归还。
- 自动更新（当前仅 Windows 正式版启用）：启动后后台检查 GitHub Releases 最新版本，下载并校验 SHA-256 后在右下角提示“重启升级 / 跳过这个版本”；替换失败自动回滚。macOS / Linux 当前为手动下载更新。
- 关于页提供项目 GitHub 仓库、Star 项目、提交 Issue 与安全问题邮箱入口。

---

## 界面预览

> 以下为四套主题的视觉设计与界面预览。

![Aurora Glass — 歌曲播放界面](design/previews/01-aurora-now.png)

| Aurora Glass · 搜索 | Neon Pulse · 歌单 |
| --- | --- |
| ![Aurora Glass — 搜索](design/previews/02-aurora-search.png) | ![Neon Pulse — 歌单](design/previews/03-neon-playlist.png) |
| **Vinyl Atelier · 音乐库** | **Editorial Mono · 创建歌单** |
| ![Vinyl Atelier — 音乐库](design/previews/04-vinyl-library.png) | ![Editorial Mono — 创建歌单](design/previews/05-editorial-create.png) |

完整可交互视觉稿见 [`design/index.html`](design/index.html)。

---

## 下载与安装

前往 [GitHub Releases](https://github.com/xsi640/x-music/releases) 下载最新版本：

- **Windows**：推荐 `x-music-<version>-windows-x64.zip`，解压后运行 `x-music-app.exe`；也可直接下载单文件 `x-music-app.exe`。发布页同时提供 `SHA256SUMS.txt` 与正式发布说明。
- **Linux**：下载 `x-music-<version>-linux-x86_64.tar.gz`，解压后得到可执行文件 `x-music-app`、`.desktop`、128px 图标与说明文件；按说明复制到 `~/.local/bin` 与 `~/.local/share/applications` 即可。当前为手动下载更新，暂未提供 `deb` / `rpm` / AppImage。
- **macOS**：下载 `x-music-<version>-macos-universal.zip`（或发布页提供的 `.dmg`），解压/挂载后拖入“应用程序”；Universal 二进制同时支持 Apple Silicon 与 Intel，最低 macOS 12。未配置签名凭据的构建为 ad-hoc 签名；配置 Developer ID 与 Notarization secrets 后发布包会自动签名并公证。当前为手动下载更新。
- 发布页统一提供 `SHA256SUMS.txt`；Windows / macOS 签名与公证为可选发布步骤，未配置对应 secrets 时会自动跳过并生成未签名/ad-hoc 预览包。

最新版本：[X-MUSIC v0.1.0 正式发布](docs/releases/v0.1.0.md)。

### 快速上手

1. 下载并启动 X-MUSIC。
2. 在“本地音乐”或“发现”页选择本地音乐文件夹，等待扫描完成。
3. 在设置中切换主题、界面语言、交叉淡入淡出与减少动态效果。
4. 在“音乐库”按全部歌曲 / 歌手 / 专辑浏览；在顶部搜索框搜索本地或在线歌曲。
5. 如需在线搜索与播放，在设置中启用可选的在线服务。

### 系统要求

- **Windows**：Windows 10 / 11 x64；
- **macOS**：macOS 12+，Intel 或 Apple Silicon；
- **Linux**：x86_64，X11 或 Wayland 桌面；源码构建需要常见图形/音频开发库（见下方）；
- 本地曲库与本地播放可完全离线使用；在线搜索与播放为可选能力；
- 未配置签名凭据时，Windows 包可能触发 SmartScreen；macOS ad-hoc 预览包可能触发 Gatekeeper 提示（可在“系统设置 → 隐私与安全性”中允许打开）。需在仓库 Actions secrets 中配置 `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD` 或 macOS 的证书与公证 secrets 才会启用签名与公证。

---

## 从源码构建

### 前置要求

- Rust **1.100.1**（仓库内 `rust-toolchain.toml` 已固定版本）；
- Windows：MSVC Build Tools 与 Windows SDK；
- macOS：Xcode Command Line Tools；
- Linux：`pkg-config`、ALSA、XKB、Wayland/X11、Fontconfig、Vulkan 与 GTK/AT-SPI 等开发库（CI 参考 `.github/workflows/cross-platform.yml`）。

### 构建与测试

```bash
git clone https://github.com/xsi640/x-music.git
cd x-music

cargo check --workspace
cargo test --workspace --quiet
cargo build --release -p x-music-app
```

产物位置：

- Windows：`target/release/x-music-app.exe`
- macOS：`target/release/x-music-app`（CI 使用 `lipo` 合并 x86_64 + arm64，再打包为 `X-MUSIC.app`）
- Linux：`target/release/x-music-app`

### 本地开发运行

```bash
cargo run -p x-music-app
```

开发构建保留多实例能力，便于并行调试；发布构建启用单实例保护。

---

## 键盘快捷键

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 聚焦搜索 | `Ctrl + K` | `Cmd + K` |
| 新建歌单 | `Ctrl + N` | `Cmd + N` |
| 打开设置 | `Ctrl + ,` | `Cmd + ,` |
| 切换静音 | `M` | `M` |
| 打开/收起歌曲播放界面 | `L` | `L` |
| 打开/收起播放队列 | `Q` | `Q` |
| 后退 / 前进 | `Alt + ←` / `Alt + →` | — |
| 关闭最上层弹窗 / 搜索 | `Esc` | `Esc` |
| 确认弹窗 / 提交弹窗 | `Ctrl + Enter` | `Cmd + Enter` |

> 文本输入框聚焦时，单字母快捷键不会抢占输入；macOS 编辑类快捷键使用 `Cmd` 组合键。完整快捷键以应用内行为为准。

---

## 数据与隐私

X-MUSIC 的默认数据位置：

| 数据 | Windows | macOS | Linux |
| --- | --- | --- | --- |
| 状态文件 `state.json` | `%APPDATA%\X-MUSIC\` | `~/Library/Application Support/X-MUSIC/` | `$XDG_DATA_HOME/X-MUSIC/` 或 `~/.local/share/X-MUSIC/` |
| 封面缓存 | `<数据目录>/covers/` | 同左 | 同左 |
| 在线歌曲缓存 | `%APPDATA%\X-MUSIC\online\`（可在设置中修改） | 应用数据目录（可修改） | 应用数据目录（可修改） |
| 在线匹配歌词缓存 | `%APPDATA%\X-MUSIC\lyrics\` | 应用数据目录 | 应用数据目录 |
| 自动更新暂存 | `%LOCALAPPDATA%\X-MUSIC\updater\` | — | — |

- 本地曲库、播放状态与设置都保存在本机，不上传本地曲库信息。
- 在线能力仅在你手动启用后用于搜索、播放、歌词与封面获取；启用状态只保存在本机。
- 当启用在线服务且本地歌曲缺少歌词时，会用标题、艺人与专辑匹配在线歌词并缓存到本机。
- 关于页、Issue 模板与发布说明会明确提醒用户：提交 Issue 前移除个人文件路径、用户名、令牌等隐私信息。

---

## 项目结构

```text
.
├─ crates/
│  ├─ x-music-core/     曲库模型、播放会话、状态持久化规则与单测
│  ├─ x-music-engine/   本地扫描、标签/封面/歌词、解码、cpal 音频输出、Provider 与在线解析
│  ├─ x-music-i18n/     中英文文案、格式本地化与文案测试
│  └─ x-music-app/      GPUI 桌面应用：窗口、主题、页面、弹层、系统集成、自动更新
├─ docs/                开发文档、设计规范、发布说明、任务跟踪
├─ design/              视觉设计稿与预览图
├─ packaging/           Linux desktop 文件与 macOS Info.plist
└─ .github/             CI / Release / Cross-platform Build 工作流与 Issue 模板
```

---

## 文档与反馈

- [文档中心](docs/README.md)
- [开发指南](docs/development.md)
- [功能设计规范](docs/design/functional-design.md)
- [多语言与本地化规范](docs/design/internationalization.md)
- [竞品功能基准](docs/design/competitive-benchmark.md)
- [任务跟踪](docs/TASKS.md)
- [问题反馈 / GitHub Issues](https://github.com/xsi640/x-music/issues)
- 安全问题或敏感报告：发送邮件至 `xsi640@gmail.com`

---

## 已知限制与路线图

> 当前 CI（Cross-platform Build）已验证 Linux x86_64 与 macOS Universal 的测试、构建与打包产物；运行时系统集成（状态栏/媒体键/MPRIS/托盘）仍需真机冒烟。

### 平台与发布

- Windows 当前正式包在未配置签名 secrets 时未代码签名；配置 `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD` 后 Release 工作流会调用 signtool 签名。
- macOS 当前预览包在未配置 secrets 时为 ad-hoc 签名；配置 Developer ID 证书与 Notary 凭据后会执行签名、公证与 stapler，并生成 `.dmg`。
- Linux 当前提供 tar.gz 构建产物；`deb` / `rpm` / AppImage 与发行版仓库分发仍在规划中。
- 自动更新目前仅在 Windows 启用；Linux / macOS 明确先采用手动下载更新，安全自更新与打包格式联动仍在规划中。
- macOS 状态栏菜单（NSStatusItem）、Now Playing / 媒体键与 Linux MPRIS / StatusNotifierItem 托盘已实现并通过 CI 编译/打包，但尚未在真实 macOS / Linux 桌面完成人工验收；部分 Linux 桌面环境（如无托盘扩展的 GNOME）可能不显示托盘图标，此时 MPRIS 仍可用。
- macOS 原生交通灯、应用菜单与 Cmd 快捷键已完成适配并通过 CI 构建，仍需真实 macOS 机器验收。

### 在线音乐

- 在线搜索与播放聚合社区公开接口（当前主要来源为网易云音乐、QQ 音乐、酷狗音乐；酷我来源暂时停用）。接口可能因地区、版权、反爬或上游变更而不稳定。
- 不保证所有曲目均可获得 320 kbps 或无损音质；部分来源可能只返回试听片段，应用会检测时长/码率并拒绝将其作为完整缓存。
- 低码率音频的 DSP 增益/修复功能暂未包含在正式版本中。

### 其他

- 当前优先保证本地播放离线可用；在线功能始终为可选能力。
- 四主题与中英文组合在不同系统 DPI、字体与窗口管理器下的细节仍在持续打磨。

---

## 致谢与许可

- 技术基础：[Rust](https://www.rust-lang.org/) · [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
- 界面字体：[Sora](https://fonts.google.com/specimen/Sora)、[Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch)、[Share Tech Mono](https://fonts.google.com/specimen/Share+Tech+Mono)、[Manrope](https://fonts.google.com/specimen/Manrope)、[Cormorant Garamond](https://fonts.google.com/specimen/Cormorant+Garamond)，均采用 SIL Open Font License。
- 工程元数据声明为 MIT 许可（见 [`Cargo.toml`](Cargo.toml)）。
- `design/research/` 中的第三方界面截图与商标仅用于设计研究记录，版权归各自权利人所有。
