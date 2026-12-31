# X-MUSIC

**为 Windows 而生的现代桌面音乐播放器 · 本地优先 · 四套主题 · 中英双语**

> 音乐是主角，界面是乐器，不是装饰品。

X-MUSIC 是一款面向 Windows 10/11 的本地优先桌面音乐播放器。它把本地曲库管理、真实音频播放、同步歌词、歌单整理与可选的在线音乐能力放进一个安静、快速、可高度定制的桌面体验里。

应用基于 **Rust + GPUI** 原生构建，提供四套完整主题、三档真实响应式布局、中英双语界面，以及不依赖账号的本地播放体验。

## 主要特性

### 本地曲库，完整管理

- 选择一个或多个本地音乐文件夹即可扫描建库，支持取消扫描与重新扫描。
- 支持 FLAC、MP3、AAC/M4A、WAV、AIFF、OGG、Opus、APE、WavPack、Musepack、Matroska、MP1/MP2 等常见格式。
- 自动读取标题、艺人、专辑、流派、年份、封面与歌词；支持 CUE 分轨与整轨镜像播放。
- 支持本地歌词文件（LRC/TXT）与内嵌歌词，优先使用本地歌词；本地缺失时自动匹配在线歌词并缓存到本地，同步高亮当前行，可点击跳转并支持翻译显示。
- 音乐库、最近播放、收藏、歌单与本地文件页面统一管理，支持多选、右键菜单与拖放操作；音乐库可按全部歌曲 / 歌手 / 专辑浏览。

### 沉浸式播放体验

- 真实音频解码与 Windows 音频输出，支持播放、暂停、停止、上下首、进度跳转与音量调节。
- 播放队列、随机播放、列表循环、单曲循环与可配置的交叉淡入淡出。
- 底部音量条支持鼠标滚轮调节，悬停即可增减音量。
- 起播、恢复、切歌与跳转平滑淡入；暂停与停止平滑淡出，减少爆音与突兀断音。
- 居中“歌曲播放界面”整合封面、歌曲信息与同步歌词，队列以右侧抽屉随时展开；点击左下角封面或歌曲名称也可进入。
- Windows 任务栏悬停缩略图提供上一曲、播放/暂停、下一曲、随机四个快捷按钮，图标与 Tooltip 随播放状态和中英文界面实时联动；托盘图标与缩略图按钮随系统浅色/深色任务栏自动切换。
- 启动时自动检查新版本，后台下载并校验 SHA-256；完成后在右下角提示“重启升级”或“跳过这个版本”，跳过的版本不会再次提示。
- Windows 托盘控制、媒体键与系统媒体控制；发布版支持单实例，重复启动会恢复并前置已有窗口。

### 按需启用的在线音乐

- 在线搜索与播放为可选能力，默认关闭，可在设置中按需启用。
- 内置社区多源聚合，支持歌曲/歌单搜索、在线播放、在线歌词与封面获取。
- 支持**边下边播**：解析到音频地址后边下载边播放，下载完成后自动进入缓存。
- 搜索页本地与在线结果使用统一歌曲表：支持多选（Ctrl/Shift）、批量播放/收藏/添加到歌单，以及右键菜单；在线结果可直接保存到歌单或收藏。搜索默认优先在线来源，滚动到列表底部自动加载更多结果。搜索为临时模式：`Esc`、清空搜索框或点击左侧导航即可关闭并返回进入前页面，左侧导航不再保留搜索入口。
- 在线搜索结果可直接添加到歌单；未下载的在线歌曲会保留来源元数据，重启后仍可从歌单继续播放。
- 在线歌曲无法解析、下载失败或本地文件缺失时自动跳过下一首，不中断整个播放队列。
- 在线缓存可在设置中管理：查看当前目录与占用空间、自定义缓存位置、恢复默认目录、一键清除缓存。
- 手动删除缓存文件后，再次播放在线缓存歌曲会自动重新下载并恢复播放。
- 清除缓存只清理 X-MUSIC 自己的在线歌曲缓存，不影响同目录其他文件。

### 四套一等主题

| 主题 | 气质 | 视觉特征 |
| --- | --- | --- |
| **Aurora Glass** | 暗色极光玻璃，沉浸播放 | 深青黑玻璃 + 青绿/紫罗兰/玫红极光 |
| **Neon Pulse** | 高能霓虹与脉冲节奏 | 深紫黑 + 电光青/洋红 |
| **Vinyl Atelier** | 暖调黑胶工坊，编辑式衬线气质 | 胡桃暖黑 + 黄铜金 |
| **Editorial Mono** | 浅色纸刊，理性克制 | 暖纸白 + 墨黑/钴蓝 |

四套主题共享相同的交互语义、快捷键与焦点行为，只替换颜色、材质、阴影、圆角与字体角色；切换主题不会中断播放、输入或队列。

### 响应式桌面布局

- 默认窗口 **1120×720**，最小支持 **960×640**。
- 按窗口宽度真实重排，而非整体缩放：
  - **Compact**（`<1120px`）：64px 图标侧栏；
  - **Medium**（`1120–1359px`）：196px 侧栏；
  - **Wide**（`≥1360px`）：224px 侧栏；
  - 歌词打开时中央区域切换为“歌曲播放界面”，播放队列使用右侧抽屉。

### 中英双语与可访问性

- 首发支持简体中文（`zh-Hans-CN`）与英文（`en-US`），界面语言与内容语言相互独立。
- 数字使用美国千分位格式；墙钟时间固定为美国 12 小时制（带 AM/PM 标记），媒体时长保持 `m:ss` / `h:mm:ss`。
- 自绘输入框支持 IME 组合态保护、选区与键盘操作；列表、按钮、菜单、弹窗与滑块提供焦点环、键盘操作与无障碍名称。
- 支持“减少动态效果”偏好。

### 本地优先的数据管理

- 曲库、歌单、收藏、最近播放、设置与播放进度自动保存到本地，无账号依赖。
- 首次启动为干净空库，不填充演示数据，不伪造播放状态。
- 状态文件采用原子写入与损坏隔离；未知 schema 版本不会静默覆盖。
- 支持删除本地文件（删除前弹窗确认，并同步清理曲库/歌单/队列引用）；CUE 整轨镜像分轨删除时仅从媒体库移除，不删除镜像/CUE 文件，并会记住隐藏状态以免重扫恢复。
- 播放队列（“播放列表”）中的曲目支持单曲移除与一键清空，不会删除任何源文件；支持创建和删除用户歌单，删除歌单不删除歌曲或本地文件。

## 界面预览

> 以下为四套主题的视觉设计与界面预览。

![Aurora Glass — 正在播放](design/previews/01-aurora-now.png)

| Aurora Glass · 搜索 | Neon Pulse · 歌单 |
| --- | --- |
| ![Aurora Glass — 搜索](design/previews/02-aurora-search.png) | ![Neon Pulse — 歌单](design/previews/03-neon-playlist.png) |
| **Vinyl Atelier · 音乐库** | **Editorial Mono · 创建歌单** |
| ![Vinyl Atelier — 音乐库](design/previews/04-vinyl-library.png) | ![Editorial Mono — 创建歌单](design/previews/05-editorial-create.png) |

完整可交互视觉稿见 [`design/index.html`](design/index.html)。

## 下载与安装

前往 [GitHub Releases](https://github.com/xsi640/x-music/releases) 下载最新版本：

- **推荐**：`x-music-<version>-windows-x64.zip`，解压后运行 `x-music-app.exe`；
- 或直接下载单文件 `x-music-app.exe`；
- 发布页同时提供 `SHA256SUMS.txt` 与正式发布说明。

最新版本：[X-MUSIC v0.1.0 正式发布](docs/releases/v0.1.0.md)。

### 快速上手

1. 下载并运行 `x-music-app.exe`。
2. 首次启动后在音乐库或发现页选择本地音乐文件夹，等待扫描完成。
3. 在设置中切换主题、界面语言、交叉淡入淡出与减少动态效果。
4. 如需在线搜索与播放，在设置中启用可选的在线服务；在线缓存目录与占用空间也在设置中管理。

### 系统要求

- Windows 10 / 11 x64；
- 在线搜索与在线播放为可选能力，本地曲库与本地播放可完全离线使用；
- 当前构建未进行代码签名，首次运行可能触发 Windows SmartScreen 提示，请选择“更多信息 → 仍要运行”。

## 数据与隐私

- 本地优先：本地曲库与本地播放可离线使用，不要求登录，不上传本地曲库信息；当在线服务已启用且本地歌曲缺少歌词时，会用歌曲标题、艺人和专辑匹配在线歌词并缓存到本机。
- 状态文件默认位于 `%APPDATA%\X-MUSIC\state.json`。
- 在线歌曲缓存默认位于 `%APPDATA%\X-MUSIC\online\`，可在设置中更改或清除。
- 封面缓存位于 `%APPDATA%\X-MUSIC\covers\`。
- 本地歌曲在线匹配到的歌词缓存位于 `%APPDATA%\X-MUSIC\lyrics\`。
- 在线服务仅在你手动启用后用于搜索、播放、歌词与封面获取；启用状态只保存在本机。

## 已知限制

- 当前正式发布包以 Windows x64 为主；仓库已提供 Linux x86_64 与 macOS Universal 的跨平台构建基础及 GitHub Actions 工作流。macOS 尚未完成 Developer ID 签名与公证，Linux/macOS 的系统托盘、媒体键与自动更新仍在逐步补齐。
- 在线音质取决于可用来源，不保证所有曲目均可获得 320 kbps 或无损音质。
- 部分在线曲目可能因来源限制、DRM 或网络问题无法播放，此时播放器会自动跳过。
- 低码率音频的 DSP 增强功能不包含在当前版本中。
- 当前构建未签名，Windows SmartScreen 可能显示安全提示。

## 文档

- [文档中心](docs/README.md)
- [问题反馈 / GitHub Issues](https://github.com/xsi640/x-music/issues)
- [开发指南](docs/development.md)
- [功能设计规范](docs/design/functional-design.md)
- [多语言与本地化规范](docs/design/internationalization.md)
- [竞品功能基准](docs/design/competitive-benchmark.md)
- [v0.1.0 发布说明](docs/releases/v0.1.0.md)
- [v0.0.5 发布说明](docs/releases/v0.0.5.md)
- [v0.0.4 发布说明](docs/releases/v0.0.4.md)
- [v0.0.3 发布说明](docs/releases/v0.0.3.md)
- [v0.0.2 发布说明](docs/releases/v0.0.2.md)

## 致谢与许可

- 技术基础：[Rust](https://www.rust-lang.org/) · [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
- 界面字体：[Sora](https://fonts.google.com/specimen/Sora)、[Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch)、[Share Tech Mono](https://fonts.google.com/specimen/Share+Tech+Mono)、[Manrope](https://fonts.google.com/specimen/Manrope)、[Cormorant Garamond](https://fonts.google.com/specimen/Cormorant+Garamond)，均采用 SIL Open Font License。
- 工程元数据声明为 MIT 许可（见 [`Cargo.toml`](Cargo.toml)）。
- `design/research/` 中的第三方界面截图与商标仅用于设计研究记录，版权归各自权利人所有。
