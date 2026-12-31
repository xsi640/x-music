# X-MUSIC Tasks

> 最后更新：2026-12-31
> 当前版本：v0.1.0（已发布）
> 测试基线：`cargo test --workspace --quiet` 219 项通过；`git diff --check` 通过
> CI 基线：Cross-platform Build `52974090059`（`bef2511`）success（Linux + macOS）；此前 `52935712712` 产物已下载核对 Linux tar.gz / macOS Universal zip

## 当前待处理

- [ ] 在真实 macOS 环境冒烟验收（交通灯/菜单/状态栏/Now Playing/媒体键/全屏）
- [ ] 在真实 Linux 桌面冒烟验收（MPRIS/StatusNotifierItem 托盘/X11+Wayland/音频/IME）
- [ ] 配置 secrets 后验证 Windows 代码签名与 macOS Developer ID 签名/公证
- [ ] 用预发布 tag 或 `workflow_dispatch` 跑一次三平台 Release 全流程，核对 DMG 与 `SHA256SUMS.txt`
- [ ] 人工功能验收清单（布局、四主题、双语、滚动/焦点/弹窗/队列/拖放/媒体键等）

## 已完成

- [x] [v0.1.0 Release](releases/v0.1.0.md) 发布与资产校验
- [x] 自动更新：启动检查、SHA-256 校验、右下角重启升级 / 跳过版本提示、Windows 替换脚本
- [x] 歌曲播放界面：中央封面 + 歌曲信息 + 居中跟唱歌词；左下封面/标题点击展开/收起
- [x] 在线搜索：结果扩容、滚动自动加载、默认在线来源、搜索临时模式、关闭恢复原页面
- [x] 在线搜索结果多选、批量操作、右键收藏/加入歌单、在线来源元数据持久化
- [x] 本地 / 在线搜索结果统一音乐库歌曲表
- [x] 音乐库分类浏览：全部歌曲 / 歌手 / 专辑；移除“全部歌曲”内的二次分类
- [x] 歌曲行由双击播放改为单击播放
- [x] 在线歌曲自动缓存：播放、添加到歌单、喜欢/收藏时自动下载；已收藏/歌单内在线歌曲启动时自动补下载（后台最多并发 2 个，播放可边下边播）
- [x] 在线源治理：停用酷我（`kw`）源，搜索仅聚合网易云 / QQ / 酷狗；酷我歌曲改匹配其他来源；拒绝 30/60 秒试听/预览片段
- [x] macOS 原生风格第一轮：原生应用菜单（含 Window → Enter Full Screen）与 Cmd 快捷键、隐藏右侧自定义按钮、预留交通灯区域、标题栏拖拽、跨平台字体回退
- [x] macOS 系统集成实现：NSStatusItem 状态栏图标与菜单、Now Playing / 媒体键（MediaPlayer FFI）、1024px 应用图标与完整 iconset（CI 编译/打包通过，待真机验收）
- [x] Linux 系统集成实现：MPRIS D-Bus 服务（`org.mpris.MediaPlayer2.xmusic`）、ksni StatusNotifierItem 托盘（CI 构建/打包通过，待真机验收）
- [x] Unix 单实例：`XDG_RUNTIME_DIR`/临时目录 Unix socket，重复启动时向已有实例发送激活请求并前置窗口
- [x] 跨平台代码审查修正：macOS 媒体命令回调返回 `NSInteger` 并注册正确 type encoding；Window 菜单补 Enter Full Screen；MPRIS `Shuffle` 改为直接设置目标值（`SystemCommand::SetShuffle(bool)`）
- [x] 跨平台 CI 确认：Cross-platform Build `52974090059`（`bef2511`）成功；此前 `52935712712` 成功并下载核对 Linux tar.gz（可执行文件权限、desktop、128px 图标、README）与 macOS Universal zip（x86_64+arm64 Mach-O `.app`、Info.plist、icns、`_CodeSignature`）
- [x] 文档同步：`README.md`、`docs/development.md`、`docs/TASKS.md` 与交接 `TASKS.md` 更新平台状态、发布流程、secrets 与手动更新策略
- [x] 全平台产品级 README 重写（Windows / macOS / Linux 平台矩阵、安装、构建、特性、隐私、路线图）
- [x] 文档任务跟踪：`docs/TASKS.md` 与 `docs/README.md` 入口
- [x] 音量条鼠标悬停滚轮调节音量
- [x] “关于”页：GitHub 仓库、Star 项目、提交 Issue、安全联系邮箱与 Issue 模板
- [x] 托盘图标与任务栏缩略图按钮跟随系统浅色/深色主题
- [x] 内存/CPU 优化：背景仅缓存当前主题、懒快照自动保存、按需重绘、列表轻量克隆
- [x] 在线孤立曲目自动重新匹配来源；非本地歌曲支持“从音乐库移除”
- [x] 手动删除在线缓存文件后，播放时自动重新下载
- [x] 移除无实际作用的歌单收藏/置顶装饰
- [x] 歌单、CUE 整轨移除、队列清理、危险操作确认弹窗
- [x] Linux / macOS 基础构建：跨平台路径、Unix 单实例、open/xdg-open、跨平台 CI 与打包资源
- [x] CI 验证：Linux x86_64 构建/测试/打包成功；macOS Universal（x86_64 + arm64）测试/构建/打包成功（ad-hoc 签名）
- [x] 提交记录：`6f4f6b4` 在线源与 macOS 首轮适配、`401176a` README 重写、`1777fbf` 在线歌曲自动缓存

## 进行中 / 下一阶段（跨平台）

- [ ] macOS 原生窗口与交互真机验收
  - [ ] 交通灯位置与标题栏留白
  - [ ] 标题栏拖拽 / 双击缩放 / 全屏
  - [ ] 原生菜单项与 Cmd 快捷键实际行为
- [ ] macOS 系统集成真机验收（实现已完成，待真机）
  - [x] 菜单栏状态图标（NSStatusItem）
  - [x] Now Playing / 媒体键（MPNowPlayingInfoCenter / MPRemoteCommandCenter）
  - [x] 1024px 应用图标与完整 iconset
  - [x] Release 工作流生成 Universal zip 与可选 `.dmg`
  - [ ] Developer ID 签名 + Notarization（需配置 secrets 后在真机验证）
- [ ] Linux 系统集成真机验收（实现已完成，待真机）
  - [x] 托盘（StatusNotifierItem / AppIndicator，GNOME 等无托盘环境降级）
  - [x] MPRIS 媒体键与系统媒体控制
  - [ ] Wayland / X11、音频输出、文件选择、IME、中文显示实测
- [ ] 跨平台发布
  - [x] 将 Linux / macOS 构建产物接入正式 Release 工作流（含统一 `SHA256SUMS.txt` 与发布说明）
  - [x] Linux / macOS 更新策略：明确先手动下载更新（非 Windows 不启用自动更新）
  - [ ] Windows 代码签名（SignPath / Azure Trusted Signing / OV/EV，需 secrets 验证）
  - [ ] 三平台 Release 工作流实际运行验证（预发布 tag / workflow_dispatch）
- [ ] 真机功能验收清单
  - [ ] 960×640 / 1120×720 / ≥1360 布局
  - [ ] 四主题 × 中英文
  - [ ] 滚动 / 焦点 / 弹窗 / 歌词 / 队列 / 多选 / 拖放 / IME / 托盘 / 媒体键
  - [ ] 在线缓存重启、播放失败自动跳过、预览片段拒绝

## 已明确暂缓 / 取消

- [x] 取消“自动崩溃/搜索故障邮件通知”：改为 GitHub Issue + 关于页反馈入口（安全问题走邮箱 `xsi640@gmail.com`）
- [x] 取消歌单收藏/置顶（无实际功能意义）
- [ ] 酷我音频源暂时停用（待接口恢复/稳定后评估重新启用）

## 常用验证

```powershell
cargo check --workspace
cargo test --workspace --quiet
git diff --check

# 本地运行调试版
cargo run -p x-music-app
```
