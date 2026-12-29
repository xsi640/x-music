# X-MUSIC 竞品功能基准

> 版本：0.1（功能设计基线）  
> 核对日期：2026-12-18  
> 范围：Spotify、Apple Music、TIDAL、Qobuz、Deezer、YouTube Music，另以 Roon 与 Plexamp 补充桌面／本地播放器视角。

## 1. 如何使用这份基准

这份文档回答三个问题：国际主流产品已经验证了哪些能力，哪些交互值得提升为 X-MUSIC 的基线，以及哪些能力不应被照搬。

它不是“功能越多越好”的清单。X-MUSIC 的取舍标准是：是否让找歌、播放、跟唱、整理音乐更直接，是否能被清楚地反馈和撤销，以及是否与本地优先架构相容。

竞品能力会随订阅方案、地区、平台和版本变化。下表只记录已从官方支持文档或产品页核实到的能力，不代表任何服务在任意地区都提供相同功能，也不构成功能对等承诺。

## 2. 能力对照矩阵

| 能力维度 | Spotify | Apple Music | TIDAL | Qobuz | Deezer | YouTube Music |
| --- | --- | --- | --- | --- | --- | --- |
| 搜索入口与范围 | 歌曲、专辑、艺人、播客、歌单、流派、心情、用户等多类结果；输入时自动补全；支持歌词匹配提示。 | 可限定搜索“你的音乐库”，支持自然语言描述和艺人／专辑建议。 | 支持曲目、艺人、专辑、歌单；支持心情／活动式描述搜索和 `@handle`。 | 搜索与音乐库并列为核心导航；保存并显示搜索历史；音乐库按专辑、艺人、歌单、曲目、厂牌组织。 | 搜索是发现音乐的基础入口，支持按内容筛选。 | 搜索可按分类过滤；支持 Sound Search、播放或哼唱找歌；Activity Feed 跟踪关注对象。 |
| 高级检索 | 支持组合 `year:`、`genre:`、`label:`、`track:`、`album:`、`artist:`、`tag:`；歌词搜索至少输入三个词。 | 以自然语言与范围切换为主，强调低门槛。 | 支持 `year:`、`decade:`、`label:`、`quality:`、`mode:atmos`、`explicit:`／`clean:`、`bpm:`，可组合条件。 | 以历史记录、分类与收藏排序辅助发现。 | Playlist Assistant 提供建议歌曲、收藏曲目、热门曲目等添加来源。 | 分类过滤和自然语言式 Ask Music；Ask Music 也明确提示生成式结果可能存在准确性问题。 |
| 歌单创建与元数据 | 桌面 `Ctrl-N` 创建；编辑名称与详情；可从曲目菜单添加；支持上传或应用内制作封面；支持删除。 | 支持个性化歌单、音乐库条目置顶；订阅音乐可加入音乐库并跨设备使用。 | 桌面端可创建歌单或文件夹；填写名称、描述和公开状态；播放时可加入歌单。 | 创建歌单时可填名称，选择公开、私有或协作；空歌单或已有歌曲都可获得个性化曲目建议。 | 可创建歌单或向现有歌单添加；Playlist Assistant 在添加时给出可筛选来源并反馈已添加状态。 | 可创建、编辑、删除歌单；支持协作、Taste match、隐私与缩略图设置。 |
| 歌单整理、恢复与导入 | 桌面端可拖动排序；支持文件夹、嵌套与拖放整理；提供保存／恢复歌单支持页。 | 音乐库可置顶；歌单、专辑与艺人可跨设备同步。 | Play Queue 可保存为歌单；歌单可放入文件夹；提供迁移导入工具。 | 支持复制歌单、把现有歌单内容加入其他歌单；收藏可按加入日期、名称、艺人等排序。 | 可恢复已删除歌单：最多 50 个，恢复窗口 30 天，需登录桌面版恢复页。 | 可编辑歌单、设置隐私与缩略图；支持服务间迁移。 |
| 队列语义 | Add to Queue；查看、拖动重排、移除与清空队列。 | 支持 Play Next／Play Later 语义；查看后续和最近播放；播放中可插入专辑并在结束后恢复原队列。 | 支持 Play Next、Add to Queue；可拖动重排、移除、清空，或把队列保存为歌单；区分正在播放、接下来与历史。 | 支持桌面歌词、收藏排序等；队列细节以客户端实际版本为准。 | 提供队列与 Flow 等连续播放机制，支持主动调整推荐方向。 | 支持对歌单、专辑、艺人或音乐库队列随机播放，以及单曲／专辑／歌单重复。 |
| 歌词 | 实时同步歌词；并非所有歌曲都有；移动端支持全屏、点击歌词分享与歌词预览开关。 | 逐行实时高亮；支持歌词翻译、发音、查看与输入；强调无歌词时可作为普通文本阅读。 | 逐行高亮而非逐词；支持滚动阅读；覆盖 41 种语言，包括简体与繁体中文；来源为 Musixmatch。 | 播放器内显示歌词，支持大屏歌词体验。 | 桌面、网页、移动端与部分 TV 支持歌词；可翻译、分享到社交平台、报告歌词问题。 | 提供 Lyrics 标签与歌词翻译。 |
| 音质与处理 | Automatic、Low、Normal、High、Very High；Premium 支持最高 24-bit/44.1 kHz FLAC；提供 EQ、音量标准化和分别配置流媒体／下载音质。 | 以空间音频、无损和跨设备体验为核心；AutoMix 按歌曲自然流动匹配过渡。 | Max 最高 24-bit/192 kHz Hi-Res FLAC；High 为 16-bit/44.1 kHz 无损；Low 最高约 320 kbps AAC；另列 Dolby Atmos；可分开设置无线网络、桌面与下载音质。 | Studio／Sublime 方案提供高解析流媒体；离线容量与缓存上限可配置，PC／Mac 端缓存有平台限制。 | 提供 MP3 与 1411 kbps FLAC；移动端可按移动网络、Wi‑Fi、Cast 分别设置；支持无缝播放、音量标准化、均衡器和 Smart Cache，移动端提供 Crossfade。 | 提供多档 AAC／OPUS 流媒体与下载音质；修改音质不会自动替换已下载内容；支持上传个人音乐。 |
| 连续播放与推荐控制 | 自动播放可在列表结束后延续相似音乐；标准随机、Fewer repeats 与 Smart Shuffle；Premium 能力有分层。 | 支持随机、重复、Crossfade 与 AutoMix；推荐依据播放行为、收藏艺人和喜欢／不喜欢反馈。 | My Mix 随近期行为变化，最多 8 个；Daily Discovery 每日 10 首；历史可生成月度／年度／全时段榜单并保存为歌单。 | 可开启或关闭列表末尾的相似／推荐曲目补充。 | Flow 可调心情与流派，并排除特定歌曲或艺人；推荐排除可管理。 | 首页可移除推荐并提供 Undo，可设置不再推荐某艺人或频道；Recap 生成周期统计与歌单。 |
| 离线、本地与个人文件 | Premium 可下载；官方说明最多 10,000 首、5 台设备，并需定期联网；Local Files 可播放用户本地保存的音频。 | 订阅音乐加入音乐库后可下载离线；云音乐库上限 100,000 首（不含已购买歌曲），单文件上限 200 MB；支持匹配。 | 专辑和歌单可下载；提供 Offline Mode；TIDAL Connect 离线时不可串流。 | 支持本地音乐、离线缓存与空间上限设置；跨设备同步音乐库。 | 支持离线收听与 Smart Cache，可调整缓存空间。 | Smart Downloads 可按历史自动下载；可手动下载歌单、歌曲、专辑；上传音乐支持 FLAC、M4A、MP3、OGG、WMA，最多 100,000 首，仅本人可播且不影响推荐。 |
| 分享、协作与多端 | 协作歌单允许添加、移除、重排；公开／私有可见性；邀请链接默认 7 天有效；Jam 支持好友共同收听和加歌；Spotify Connect 跨设备控制。 | 支持 SharePlay 同步听歌；同一账号可同步音乐库、歌单、下载与收藏。 | 公开歌单、Play Queue、TIDAL Connect；提供迁移导入。 | 协作歌单；分享链接要求歌单先设为公开；Qobuz Connect 共享队列并跨设备播放。 | Deezer Connect；可把其他服务音乐迁移到 Deezer。 | 可分享歌曲、专辑、歌单、播客和带时间戳的链接；支持 Samples；跨设备同步。 |
| 歌曲与内容上下文 | 歌曲、专辑、艺人资料与歌单在同一搜索和播放链路中。 | 强调编辑内容、专辑与艺人资料、歌词和音乐库的统一体验。 | 专辑、艺人、混音与历史内容由播放链路串联。 | 强调专辑、厂牌、编辑内容与 Hi‑Fi 语境。 | 提供歌曲上下文与 Flow 连续发现。 | 提供歌曲 Credits（词曲作者、制作人、表演者，依赖厂牌／发行方元数据）；Samples 提供短片段预览。 |

### 桌面发烧与本地播放器补充

| 产品 | 官方页面明确强调的能力 | 对 X-MUSIC 的启发 |
| --- | --- | --- |
| Roon | 聚合音乐库并补充艺人简介、评论、照片、歌词、演出信息与 Credits；支持多种家庭输出协议与发烧级音频引擎。 | 本地库不只是文件表，还可以成为可阅读、可探索的音乐资料库；但这些增强不能阻塞基础播放与搜索。 |
| Plexamp | Gapless、响度均衡、Sweet Fades、预缓存、智能歌单与电台、歌词、自动播放、十段均衡器、相关曲目、采样率匹配、相似音频检索与可视化背景。 | “最好的桌面播放器”应把音质链路、连续性、相关性和视觉氛围都纳入设计，且每项处理都要可见、可关闭、可解释。 |

## 3. 从竞品到 X-MUSIC 的产品决策

| 观察到的成熟模式 | X-MUSIC 的决策 | 不照搬的部分 |
| --- | --- | --- |
| 歌单创建需要同时处理信息、选歌、排序、封面和反馈。 | 采用单工作区创建流程：基本信息、选歌、已选排序、实时汇总、草稿自动保存、`Ctrl+Enter` 提交。 | 不做冗长多页向导，不把“下一步”变成每次操作的必经路径。 |
| 删除歌单很容易造成不可逆损失，Deezer 提供明确恢复窗口。 | 默认进入回收站，Toast 提供即时 Undo，回收站目标保留 30 天；永久清除才二次确认。 | 不对每个可逆操作都弹确认框。 |
| Play Next、Add to Queue、手动重排、历史与“保存队列”已被验证。 | 队列是独立且可解释的播放会话；重排队列不改变原歌单顺序；清空队列保留当前曲目；P1 可保存队列为歌单。 | 不把临时队列和歌单顺序混成同一份数据。 |
| 主流平台都在歌词上提供同步高亮，部分提供翻译与分享。 | P0 保证同步逐行高亮、点击跳转、手动滚动时暂停跟随和恢复跟随；翻译、偏移校准与分享按阶段推进。 | 在歌词数据只有纯文本时伪装同步；在无增强时间轴数据时承诺逐词高亮。 |
| Spotify 与 TIDAL 证明高级检索对重度用户有价值。 | 先做本地全文索引和清晰的结果分组，再加入 `year:`、`genre:`、`artist:`、`album:`、`track:`、`tag:` 等可解释操作符。 | 不把语法错误静默忽略；不为了语法完整牺牲普通搜索的直接性。 |
| 主流平台在推荐中提供喜欢／不喜欢、移除推荐、排除艺人和可逆反馈。 | 推荐区必须说明来源和反馈入口；P1 起支持“不感兴趣”、撤销与排除规则。 | P0 不接入真实推荐后端，也不杜撰热门榜或个性化算法。 |
| 高端播放器提供 EQ、响度、Crossfade、Gapless 与独占输出。 | 每项 DSP 都显式展示开关和生效状态；独占／比特完美路径与处理链互斥时明确提示。 | 不把“无损文件”写成“完整链路无损”，不隐藏重采样或 DSP 状态。 |
| 本地文件、下载、缓存是三个不同概念。 | 在界面、设置和数据模型里分开表达本地音乐、离线下载与临时缓存；清除缓存不影响下载和本地文件。 | 不用一个“存储”数字让用户误以为清理缓存会删除歌单或下载。 |
| 多端同步、协作和跨设备播放是独立生态能力。 | 先固定本地数据主副本与单机体验，再通过 Provider／同步层扩展；冲突永不静默覆盖。 | P0 不伪造账号、云同步或分享链接，不用在线依赖阻塞本地播放。 |
| 国际音乐平台普遍用多语言界面、系统语言适配与歌词翻译服务不同地区用户。 | 从 P0 建立集中消息、格式化和字体回退服务；界面语言、地区格式与内容语言互相独立；切换界面语言不中断播放与草稿；每种发布语言经母语审校和真实任务验收。 | 不用机器翻译填满语言列表，不用界面语言过滤或翻译曲名、歌词与用户歌单；RTL 界面未完整验收前不宣称支持。 |

## 4. 官方参考来源

以下链接用于支持矩阵中的事实。访问日期均为 2026-12-18。

### Spotify

- 创建和编辑歌单：<https://support.spotify.com/us/article/create-playlists/>
- 协作歌单：<https://support.spotify.com/us/article/collaborative-playlists/>
- 歌单隐私与访问：<https://support.spotify.com/us/article/playlist-privacy-and-access/>
- 歌单封面：<https://support.spotify.com/us/article/add-playlist-cover/>
- 歌单文件夹：<https://support.spotify.com/us/article/playlist-folders/>
- 保存和恢复歌单：<https://support.spotify.com/us/article/save-recover-playlists/>
- 播放队列：<https://support.spotify.com/us/article/play-queue/>
- 歌词：<https://support.spotify.com/us/article/lyrics/>
- 搜索：<https://support.spotify.com/us/article/search/>
- 搜索自动补全：<https://support.spotify.com/us/article/search-autocomplete/>
- 音质：<https://support.spotify.com/us/article/audio-quality/>
- 无损音频：<https://support.spotify.com/us/article/lossless-audio-quality/>
- 均衡器：<https://support.spotify.com/us/article/equalizer/>
- 音量标准化：<https://support.spotify.com/us/article/volume-normalization/>
- 自动播放：<https://support.spotify.com/us/article/autoplay/>
- 随机播放：<https://support.spotify.com/us/article/shuffle-play/>
- 本地文件：<https://support.spotify.com/us/article/local-files/>
- Spotify Connect：<https://support.spotify.com/us/article/spotify-connect/>
- 离线收听：<https://support.spotify.com/us/article/listen-offline/>
- Jam：<https://support.spotify.com/us/article/jam/>

### Apple Music

- Apple Music 使用手册：<https://support.apple.com/guide/music/welcome/mac>
- 新功能（歌词、置顶、AutoMix）：<https://support.apple.com/guide/music/whats-new-in-apple-music-mus53b147b2f/1.7/mac/27>
- 队列：<https://support.apple.com/guide/music/queue-your-songs-musb1e6d1c76/mac>
- 从音乐库播放：<https://support.apple.com/guide/music/play-songs-from-your-library-mus36265ad9/mac>
- 搜索音乐：<https://support.apple.com/guide/music/search-for-music-mus896f20db7/mac>
- 添加与下载音乐：<https://support.apple.com/guide/music/add-and-download-music-mus02acedfe/mac>
- 跨设备访问音乐库：<https://support.apple.com/guide/music/access-your-music-library-on-all-your-devices-musa3dd5209/mac>
- 推荐内容：<https://support.apple.com/guide/music/stream-recommended-songs-musa79bdeff/mac>

### TIDAL

- 搜索：<https://support.tidal.com/hc/en-us/articles/53869385897873-Search-on-Tidal>
- Hi‑Res FLAC：<https://support.tidal.com/hc/en-us/articles/17412130162961-HiRes-FLAC-audio>
- 更改音质：<https://support.tidal.com/hc/en-us/articles/360003650917-Change-sound-quality-level>
- 歌词：<https://support.tidal.com/hc/en-us/articles/4404289436433-View-lyrics>
- 播放队列：<https://support.tidal.com/hc/en-us/articles/360004182777-Play-Queue>
- 创建歌单：<https://support.tidal.com/hc/en-us/articles/201314721-Create-a-playlist>
- 离线下载：<https://support.tidal.com/hc/en-us/articles/115005843285-Download-Music-and-Listen-Offline>
- TIDAL Connect：<https://support.tidal.com/hc/en-us/articles/360004565898-Tidal-Connect>
- My Mix：<https://support.tidal.com/hc/en-us/articles/360000702697-My-Mix>
- Daily Discovery：<https://support.tidal.com/hc/en-us/articles/23351150845329-Daily-Discovery>
- 播放历史：<https://support.tidal.com/hc/en-us/articles/360009257397-Your-History>
- Exclusive Mode：<https://support.tidal.com/hc/en-us/articles/28548110049681-Exclusive-Mode>

### Qobuz

- 播放器与歌词：<https://help.qobuz.com/en/articles/909196-how-do-i-access-the-player-and-display-lyrics>
- 音乐库与搜索：<https://help.qobuz.com/en/articles/909201-how-do-i-find-my-library-and-search>
- 创建歌单：<https://help.qobuz.com/en/articles/10134-how-to-create-a-playlist-on-qobuz>
- 协作歌单：<https://help.qobuz.com/en/articles/10147-how-do-i-create-a-collaborative-playlist>
- 分享歌单：<https://help.qobuz.com/en/articles/10144-how-can-i-share-a-playlist>
- 收藏排序：<https://help.qobuz.com/en/articles/10155-how-can-i-sort-my-favourites>
- 高解析流媒体：<https://help.qobuz.com/en/articles/10140-how-do-i-stream-in-hi-res>
- 离线与本地音乐：<https://help.qobuz.com/en/articles/10143-how-much-music-can-i-listen-to-and-manage-offline>
- 自动播放：<https://help.qobuz.com/en/articles/10131-how-do-i-activate-or-deactivate-autoplay>

### Deezer

- 功能栏目：<https://support.deezer.com/hc/en-gb/sections/115001336665-Features>
- 歌单栏目：<https://support.deezer.com/hc/en-gb/sections/200312752-Playlists>
- 音质：<https://support.deezer.com/hc/en-gb/articles/115003865685-Deezer-Audio-Quality>
- 播放、分享与翻译歌词：<https://support.deezer.com/hc/en-gb/articles/115004271149-Play-Share-And-Translate-Lyrics-with-Deezer>
- 无缝播放：<https://support.deezer.com/hc/en-gb/articles/360009451678-Gapless-playback>
- 音量标准化：<https://support.deezer.com/hc/en-gb/articles/360005369938-Volume-Normalization-on-Deezer>
- Crossfade：<https://support.deezer.com/hc/en-gb/articles/115003862085-Deezer-Crossfade>
- 均衡器：<https://support.deezer.com/hc/en-gb/articles/115003861425-Deezer-Equalizer>
- 离线收听：<https://support.deezer.com/hc/en-gb/articles/115003884605-Listen-To-Deezer-Offline>
- Smart Cache：<https://support.deezer.com/hc/en-gb/articles/115003875089-Deezer-Data-And-Smart-Cache-FAQs>
- Playlist Assistant：<https://support.deezer.com/hc/en-gb/articles/360017378658-Use-Deezer-s-Playlist-Assistant>
- 创建或添加到歌单：<https://support.deezer.com/hc/en-gb/articles/115003746149-Create-A-Playlist-Or-Add-To-An-Existing-Playlist-on-Deezer>
- 恢复已删除歌单：<https://support.deezer.com/hc/en-gb/articles/115003736489-Recover-A-Deleted-Deezer-Playlist>
- Flow：<https://support.deezer.com/hc/en-gb/articles/115004367189-Improve-Your-Deezer-Flow-And-Play-Flow-s-Moods-and-Genres>
- 推荐排除：<https://support.deezer.com/hc/en-gb/articles/360004367258-Exclude-An-Artist-Or-Track-From-Deezer-Recommendations>
- Deezer Connect：<https://support.deezer.com/hc/en-gb/articles/5449309457949-Deezer-Connect>

### YouTube Music

- 查找音乐与播客：<https://support.google.com/youtubemusic/answer/13401025?hl=en>
- 歌词、音乐库与上传：<https://support.google.com/youtubemusic/answer/6313542?hl=en&co=GENIE.Platform%3DDesktop>
- 队列、随机与重复：<https://support.google.com/youtubemusic/answer/9205192?hl=en&co=GENIE.Platform%3DDesktop>
- 离线与 Smart Downloads：<https://support.google.com/youtubemusic/answer/6313535?hl=en&co=GENIE.Platform%3DDesktop>
- 创建和编辑歌单：<https://support.google.com/youtubemusic/answer/7205933?hl=en&co=GENIE.Platform%3DDesktop>
- 音质：<https://support.google.com/youtubemusic/answer/9076559?hl=en&co=GENIE.Platform%3DDesktop>
- 歌曲 Credits：<https://support.google.com/youtubemusic/answer/13420518?hl=en>
- 分享：<https://support.google.com/youtubemusic/answer/9198182?hl=en>
- Samples：<https://support.google.com/youtubemusic/answer/13468882?hl=en>
- Ask Music：<https://support.google.com/youtubemusic/answer/17090260?hl=en>
- Recap：<https://support.google.com/youtubemusic/answer/11418178?hl=en>
- 上传个人音乐：<https://support.google.com/youtubemusic/answer/9716522?hl=en>

### 桌面与本地播放器

- Roon：<https://roon.app/en/>
- Plexamp：<https://plexamp.com/>
