# X-MUSIC

**为 Windows 而生的现代桌面音乐播放器 · A modern desktop music player built with Rust & GPUI**

> 音乐是主角，界面是乐器，不是装饰品。

X-MUSIC 是一个本地优先、原生桌面、双语一等公民的音乐播放器项目。我们不追求把功能堆满屏幕，而是希望每一次找歌、播放、跟唱、整理和重新发现音乐，都比预期少一步、少一次等待、少一次猜测。

项目使用 **Rust 1.100.1（edition 2024）+ GPUI 0.3.0 + `gpui_platform` 0.3.0**，以国际化现代播放器与顶级设计网站为参考，目标是做出视觉、排版、交互和工程细节都经得起挑剔的桌面音乐体验。

> [!NOTE]
> 当前 `main` 可在 Windows 上通过 `cargo run -p x-music-app` 启动，已接入四主题、本地扫描/播放、歌词、在线 Provider 与持久化；最新验证状态、已知限制与未人工验收项见 [`TASK.md`](./TASK.md)。
>
> 推送 `v*` 标签（或手动运行 **Actions → Release → Run workflow**）会自动执行 workspace 测试、构建 Windows x64 发布包，并在 GitHub Release 中生成自动更新说明与下载说明。

## 视觉概念

五张高保真设计稿对应四套主题；其中 **Aurora Glass** 用「正在播放」和「搜索」两个视图验证不同信息密度下的材质与层级。设计稿是视觉方向与气质验证，不代表所有交互已经在 Rust 中实现。

![Aurora Glass — 正在播放](design/previews/01-aurora-now.png)

| Aurora Glass · 搜索 | Neon Pulse · 歌单 |
| --- | --- |
| ![Aurora Glass — 搜索](design/previews/02-aurora-search.png) | ![Neon Pulse — 歌单](design/previews/03-neon-playlist.png) |
| **Vinyl Atelier · 音乐库** | **Editorial Mono · 创建歌单** |
| ![Vinyl Atelier — 音乐库](design/previews/04-vinyl-library.png) | ![Editorial Mono — 创建歌单](design/previews/05-editorial-create.png) |

全部设计稿以可交互 HTML 形式保存在 [`design/index.html`](./design/index.html)，可直接在浏览器中打开查看。

## 设计理念

- **音乐优先**：封面、歌词、队列和声音占据注意力；视觉可以强烈，操作必须安静、明确、可预测。
- **真实重排，不是整体缩放**：默认窗口 **1120×720**、最小 **960×640**。窗口变小时改变侧栏、歌词呈现方式、间距与信息密度，保证核心操作仍然可用。
- **一致系统，四种皮肤**：四套主题共享组件语义、快捷键、焦点与反馈，只替换颜色、材质、阴影、圆角和字体角色。
- **双语不是补丁**：`zh-Hans-CN` 与 `en-US` 从数据模型和组件层同时设计；界面语言、地区格式与内容语言互相独立。
- **本地优先**：P0 核心闭环不依赖账号、网络或某一家音乐平台；未连接、缺失和失败状态必须诚实说明。
- **细节即品质**：正文不小于 12px，功能性辅助文字不小于 11px；时间与计数使用等宽数字；每个 hover、focus、selected、disabled、loading 与 error 状态都要被认真设计。

## 主题与响应式

| 主题 | 气质 | 表面与强调色 |
| --- | --- | --- |
| **Aurora Glass** | 暗色极光玻璃，封面取色与沉浸播放 | 深青黑玻璃 + 青绿/紫罗兰/玫红极光 |
| **Neon Pulse** | 高能霓虹与脉冲节奏 | 深紫黑 + 电光青/洋红 |
| **Vinyl Atelier** | 暖调黑胶工坊，编辑式衬线气质 | 胡桃暖黑 + 黄铜金 |
| **Editorial Mono** | 浅色纸刊，理性、克制、高对比 | 暖纸白 + 墨黑/钴蓝 |

响应式由 `LayoutMetrics` 驱动，按真实断点重排：

| 断点 | 窗口宽度 | 侧栏 | 歌词栏 |
| --- | --- | --- | --- |
| **Compact** | `< 1120px`（最小 960px） | 64px 图标栏，不显示文字标签 | 286px overlay 抽屉 |
| **Medium** | `1120–1359px` | 196px，带标签 | 272px 内联歌词栏 |
| **Wide** | `>= 1360px` | 224px，带标签 | 306px 内联歌词栏 |

窗口、主题与排版约定详见 [`docs/functional-design.md`](./docs/functional-design.md) 与 [`docs/internationalization.md`](./docs/internationalization.md)。

## 功能蓝图与当前实现

产品规范覆盖发现页、全局搜索、歌单详情、音乐库、最近播放、收藏、本地音乐、设置、新建歌单、播放队列、加入歌单、歌词与播放器 Dock。下表严格区分**设计目标**与**当前快照的真实状态**。

| 能力 | 设计目标 | 当前状态（2026-12-18） |
| --- | --- | --- |
| **发现与音乐库** | 发现页、最近播放、收藏、本地曲库与欢迎空态 | `discover.rs`、`pages.rs` 已有演示数据页面实现；整包未编译，未做运行验收 |
| **搜索歌曲与歌单** | 全局搜索、结果筛选、歌单优先、键盘选择、Provider 局部失败 | `search_page.rs` 与 `x-music-core` 有演示数据搜索逻辑和界面；无真实索引、无在线 Provider |
| **歌单管理** | 创建/编辑歌单、选歌、去重、批量操作、拖动排序、封面、草稿恢复 | `create_playlist.rs`、`playlist_page.rs`、`overlays.rs` 已有表单校验、选歌与加入歌单的演示逻辑；仅内存状态，无持久化/拖放/草稿恢复 |
| **播放与队列** | 真实解码与输出、播放/暂停/seek、上下首、随机/循环、队列管理 | 仅以 250ms 定时器模拟进度；支持演示队列与播放状态切换，**没有音频引擎** |
| **歌词** | 同步逐行、点击跳转、当前行高亮、手动滚动暂停跟随、翻译入口 | `lyrics_panel.rs` 仍是旧版骨架；未接入真实时间轴，未运行验收 |
| **主题与响应式** | 四套完整主题 + 三档真实重排 + 可访问状态 | `theme.rs` 令牌与 `responsive.rs` 断点代码已写；`x-music-app` 当前无法编译，尚无真实截图验收 |
| **国际化** | 中英双语、地区格式独立、CJK/拉丁混排、IME 安全 | `x-music-i18n` 字典、格式化与 6 个测试通过；已知 12 小时制缺陷；CJK 字体回退未实机验收 |
| **设置与数据恢复** | 主题/语言/地区/时钟/播放偏好持久化与启动恢复 | 状态保存在内存 `AppState`；重启回到演示数据，尚未写盘 |

更多交互契约（快捷键、焦点陷阱、`Esc`、`Ctrl+Enter`、滑块键盘操作、多选、右键、拖放、虚拟列表等）已在设计规范中定义，但多数尚未在源码实现。

## 工程结构

```text
x-music/
├─ crates/
│  ├─ x-music-app/        GPUI 桌面应用：入口、状态容器、主题、响应式、自绘输入与全部 UI 组件
│  ├─ x-music-core/       领域模型、演示数据、搜索/播放/队列/歌单/收藏状态变换与单元测试
│  └─ x-music-i18n/       中英双语字典、MessageKey、tr/trf、数量/日期/时长格式化
├─ design/                五套视觉概念稿（HTML/CSS）、预览图、设计研究与字体资产
├─ docs/                  功能设计、竞品基准、国际化与本地化规范
├─ vendor/gpui-macros/    随仓库跟踪的 GPUI 宏源码副本
├─ AGENTS.md              Agent 工作指南与项目红线
└─ TASK.md                最新开发交接、已知错误、优先级与未验证清单
```

核心架构决策：

- **单一状态源**：`XMusicApp` 持有 `AppState`、`Theme`、`Locale`、输入实体与滚动句柄；业务规则优先放在 `x-music-core`，组件只负责渲染和派发动作。
- **统一组件入口**：所有组件采用 `render(app: &mut XMusicApp, window: &mut Window, cx: &mut Context<XMusicApp>) -> impl IntoElement`。
- **主题令牌**：组件只消费 `Theme` 令牌，不散落硬编码颜色；浅色 `Editorial Mono` 使用独立浅色表面语义，不复用暗色玻璃或固定黑阴影。
- **国际化约束**：所有用户可见文案通过 `MessageKey` + `tr`/`trf` 获取，界面语言与地区格式分离。
- **GPUI 原生交互**：自绘 `TextInput` 保留选区与 IME 组合态保护；标题栏使用 `WindowControlArea::{Drag, Min, Max, Close}`，不依赖已在 Windows 上未实现的 GPUI 移动/双击 API。

## 快速开始

### 环境要求

- Windows 10/11（当前平台目标；其他平台尚未验证）
- Rust 工具链通过 [`rust-toolchain.toml`](./rust-toolchain.toml) 固定为 **1.100.1**，包含 `rustfmt` 与 `clippy`；推荐使用 rustup 自动安装
- Windows MSVC 构建工具与 Windows SDK（GPUI 桌面包的链接依赖）

### 获取与验证

```powershell
git clone https://github.com/xsi640/x-music.git
cd x-music

cargo fmt --all -- --check
cargo check --workspace
cargo test -p x-music-core -p x-music-i18n --quiet
cargo test --workspace
cargo run -p x-music-app
```

> 当前基线：`cargo test --workspace --quiet` 通过；`cargo fmt --all -- --check` 受历史未格式化源码影响，仅在明确同意后执行全仓格式化。完整状态见 [`TASK.md`](./TASK.md)。


直接查看视觉稿：用浏览器打开 [`design/index.html`](./design/index.html)；设计预览图位于 [`design/previews/`](./design/previews)。

### 下载发布版

- 前往 [GitHub Releases](https://github.com/xsi640/x-music/releases) 下载最新版本。
- `x-music-<tag>-windows-x64.zip`：包含 `x-music-app.exe` 与运行说明 `README.txt`。
- `x-music-app.exe`：可直接运行的 Windows x64 单文件。
- 发布流程由 [`.github/workflows/release.yml`](./.github/workflows/release.yml) 自动执行：`v*` 标签推送或手动 `workflow_dispatch` 触发，运行 workspace 测试、`cargo build --release -p x-music-app`、打包与生成 Release 说明。

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [`docs/functional-design.md`](./docs/functional-design.md) | 产品愿景、P0/P1/P2 边界、信息架构、视觉/交互契约、播放/搜索/歌单/歌词子系统与验收标准 |
| [`docs/internationalization.md`](./docs/internationalization.md) | 双语策略、字体回退、地区格式、CJK/拉丁混排、IME、长译文布局与验收 |
| [`docs/competitive-benchmark.md`](./docs/competitive-benchmark.md) | Spotify、Apple Music、TIDAL、Qobuz、Deezer、YouTube Music 等的功能基准与产品取舍 |
| [`TASK.md`](./TASK.md) | 跨机器交接：真实 Git 快照、编译错误、已完成/未完成工作、风险与下一步优先级 |
| [`AGENTS.md`](./AGENTS.md) | 给 Agent/贡献者的仓库规则：视觉、GPUI、i18n、修改纪律、验证与协作方式 |

## 路线图

按依赖与风险排序：

1. **恢复绿色基线**：修复 `titlebar.rs`、`sidebar.rs` 与未使用导入；让 `cargo fmt`、`cargo check --workspace`、`cargo test --workspace` 全部通过。
2. **实机视觉验收**：在 Windows 上启动应用，覆盖 960×640、1120×720、`>=1360`、四主题、中英双语；修正溢出、对比度、焦点与字号问题。
3. **完成外壳与沉浸体验**：重建侧栏/标题栏，升级 `lyrics_panel.rs`（同步逐行、当前行、点击 seek、手动滚动暂停跟随）与 `player_dock.rs`（可拖动进度/音量、键盘操作）。
4. **补交互与可访问性基线**：全局快捷键、焦点环与焦点陷阱、`Esc`/`Ctrl+Enter`、IME 保护、焦点回退、列表键盘导航与多选。
5. **完成真实 P0 本地能力**：本地文件扫描与元数据/封面、音频解码输出、真实队列/seek/音量、歌词解析、磁盘持久化与启动恢复。
6. **P1 扩展**：以合法 Provider 接口接入在线搜索/流媒体/在线歌词，补编辑歌单、拖放排序、翻译与更多语言。

## 贡献与协作

- 开始修改前先读 [`AGENTS.md`](./AGENTS.md) 与 [`TASK.md`](./TASK.md)；产品规范与代码冲突时先确认事实，不靠猜测。
- 保持改动聚焦：不修无关 bug，不用删除功能或空实现换取“编译通过”。
- 视觉改动不能只凭编译判定完成，必须在真实 Windows 窗口中完成多尺寸、多主题、双语验收。
- 主题色走 `Theme` 令牌，文案走 `x-music-i18n`，新格式逻辑配单元测试。
- 除非任务明确要求，不提交 `target/`、`.serena/`、临时文件，也不擅自 `commit` / `push`。

## 致谢与许可

- 技术基础：[Rust](https://www.rust-lang.org/) · [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
- 随应用打包的界面字体：[Sora](https://fonts.google.com/specimen/Sora)、[Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch)、[Share Tech Mono](https://fonts.google.com/specimen/Share+Tech+Mono)、[Manrope](https://fonts.google.com/specimen/Manrope)、[Cormorant Garamond](https://fonts.google.com/specimen/Cormorant+Garamond)，均为 SIL Open Font License；Sora 许可证见 [`Sora-OFL.txt`](./crates/x-music-app/assets/fonts/Sora-OFL.txt)
- 视觉研究参考了国际设计网站与主流音乐播放器的公开界面；`design/research/` 中的第三方截图与商标仅作设计研究记录，版权归各自权利人所有。
- 工程元数据声明为 MIT 许可（见 [`Cargo.toml`](./Cargo.toml)）；正式发布前应补齐根目录 `LICENSE` 文件并复核第三方资产许可。
