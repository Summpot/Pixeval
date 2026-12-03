# 移动端 UI 改版验收记录

本次验收对应 [移动端界面与体验改善计划](NSH_MOBILE_UI_PLAN.md)。基线为本地 `33d1f6ce382fd1335dd25d4ed1bb3327e0c10fb7`，工作分支为 `feat/nsh-mobile-ui`。原始证据保存在 `%LOCALAPPDATA%\PixevalNshValidation\evidence\ui-33d1f6ce`。下表只记录本轮已执行的检查。

| 阶段 | 状态 | 本轮证据及剩余条件 |
| --- | --- | --- |
| 0 设计系统 | 通过 | 实现 `486e62ad`。`nsh check` 退出 0，Node 24/24 通过。45 个 SVG 全部映射，浅色/深色最小正文对比度为 6.00/6.89，控件为 3.20/3.13。Headless 面板取消/应用、开关和分段选择测试 1/1 通过；双端实测见下。 |
| 1 信息架构 | 通过 | Android Headless 导航 1/1、首页 2/2、启动恢复 1/1、账号 1/1 通过。双端三尺寸访客导航、留白、首页与草稿恢复均通过。双端固定数据登录首页封面与两个合成账号间的草稿隔离均已验证。 |
| 2 Rust 接口 | 通过 | 实现 `8f9e7ec4`，测试修复 `ceb05b39`。固定详情 5/5、发现 9/9、实际 QuickJS 桥 1/1 通过，`nsh check` 退出 0。完整锁定 Rust 测试 104/104 通过，所有预期测试目标均有结果。 |
| 3 浏览 | 通过 | 定版产品 `6ee9b9c6`。两端固定应用的真实浏览、封面像素、分页与重试，普通应用链接和手机/平板详情全部通过。独立网格四语两端通过，API 26 输入聚焦后的筛选和 API 37 作者详情经账号页返回均有修复前后证据。 |
| 4 阅读与评论 | 通过 | 出口提交 `30dc27f9`。32 个目标的 110 项 Rust/Headless 和 26 项 Node 检查均通过。API 26/37 各八组 Android 任务通过，包括像素零位移、实际 44dp 滑块、2.0× 小说控件与真实 TalkBack 服务。切章性能复测归入阶段 6，详见下文。 |
| 5 下载、工具与设置 | 通过 | 计划列名的九组 Rust/Headless 均通过。API 26 与 37 各 16/16，使用 R3 验证键盘关闭后的首次队列筛选点击，三项图片任务使用 R2。两端共有 32 项最终取证。 |
| 6 综合门禁 | R6 未通过。API 26、37 性能各 6/8 | 产品源 `2df75983e`。主机、双端 72 个视觉场景、八项设备回归均通过。两端分别有五项内存指标和暖组帧耗时通过，章节与混合冷组帧耗时超出原门槛。 |

R7 已从本地产品修订 `56575a9561b0eb2983cb538eee4e8351580789cb` 构建并独立复核两个 x86_64 APK。普通服务包 `phase6-r7-candidate/Pixeval.apk` 的 SHA-256 为 `f8b38ac5dd77a403b89462e02e5100be413c10923f0a16fdc8a4e94af3a7edbf`，固定数据包 `phase6-r7-offline/Pixeval UI Offline Fixture.apk` 为 `14e36884e0a7878da74e155960075d1b0049aadac2e487deb9ad48b5c5e46f38`。普通包使用正常服务实现，固定包使用文件响应与合成账号。复跑清单为 `phase6-after-r6-template/phase6-r7-bound.json`，双包来源、签名、载荷核对及摘要位于 `phase6-r7-build-preflight/paired-release.json`、`phase6-r7-artifacts.json` 与 `phase6-r7-SHA256SUMS.txt`。本次构建退出 0，状态为 `verified-stock-only`。R7 的完整双端裁定仍待验收。

最新产品源码为 `e6a193987`。相对已打包的 R7，已补上重复构建时的 Java 类隔离，以及瀑布流旋转返回的位置恢复。后者在 API 26 的同起点对照为 −389 / 0 / −389 px，并已有千页漫画应用入口的红绿回归。R7 在 API 37 原版 / R7 / 原版独立冷组的帧耗时 P95 为 50.07 / 53.29 / 47.02 ms。最终组合 APK、双端完整对照和阶段 6 通过结论仍待完成。

最新一次完整双端验收为 R6。其后的本地产品修复已单独提交，组合版本仍待正式验收，当前进度记于证据根目录的 `latest-progress.json`。R6 两包位于同一证据根目录。正常服务候选 `phase6-r6-candidate/Pixeval.apk` 已验证隔离访客和本地媒体路径；固定数据候选 `phase6-r6-offline/Pixeval UI Offline Fixture.apk` 使用文件响应与合成账号。双包摘要见 `phase6-r6-SHA256SUMS.txt`。当前阶段见 `phase6-r6-supervisor/latest.json` 和 `latest-progress.json`。真实在线账号、生产签名和商店发布未验收。

此前 R3 在 API 26、37 均有七项性能比较未通过，R4 局部试验在 API 26 也有七项未通过。两版原始测试、制品、失败和对照记录均保留，详见下方各版小节。

## 环境

| 模拟器 | Android | ABI | 本轮状态 |
| --- | --- | --- | --- |
| `emulator-5594` (`Pixeval_RC_26`) | API 26 | x86_64 | ADB 已核对 SDK、ABI 与开机完成状态。 |
| `emulator-5572` (`Pixeval_Perf_37_GPU`) | API 37 | x86_64 | ADB 已核对 SDK、ABI 与开机完成状态。 |

主机使用仓库锁定的 Native Shell `c02c43209181896d7925e28ff43a4e43aba0d8eb` 和 Android NDK `28.2.13676358`。模拟器界面检查均由脚本采集，测试数据及涉及的应用标识随各阶段归档。真实 Pixiv 服务、真实账号、商店分发未验证。

`phase0-environment.json` 记录 CLI 哈希及 AVD 基线，`phase0-node.log` 和 `phase0-ui-headless.log` 记录主机结果。静态扫描在 43 个旧业务页中找到 284 处裸 `Button`/`Input`，阶段 6 须完成迁移并通过全量严格检查。

API 37 预装 TalkBack 17.0，其最低 SDK 为 28。API 26 使用 [Google Eyes-Free 存档](https://code.google.com/archive/p/eyes-free/downloads) 的 TalkBack 3.5.0 r105，APK SHA-256 为 `7ab59c9b2c44bccf52d77fbeef4b184acc92000ca4033358e2439a334985a183`。`tools/talkback26/bound.json` 记录该服务已在 API 26 绑定并启用触摸探索，探针运行后还原了无障碍设置。应用内的阅读器与队列读屏任务单独在后续阶段验证。

## Phase 0 双端控件预览

两台 AVD 从 `io.github.pixeval.tests.uipreview/com.longbridge.nsh.AppActivity` 打开共享组件夹具，使用固定文字、开关和 30%/70% 进度值。切换系统明暗、点击开关和主按钮后，脚本采集实际像素及无障碍几何。每种模式均核对页面、卡片、输入和主按钮的 4 个预期表面色。API 37 的预期取自 Android 系统颜色资源。

| 系统 | 最低实测正文对比度 | 最低开关对比度 | 最低进度条对比度 |
| --- | ---: | ---: | ---: |
| API 26 | 7.75:1 | 6.00:1 | 6.40:1 |
| API 37 | 6.49:1 | 5.01:1 | 5.03:1 |

设备安装文件与 `phase0-preview/Pixeval UI Preview.apk` 的 SHA-256 均为 `73ba701ce3aa07ff781f11601c948f1a181cd76890e65e2cf7dbd24ca8c10205`。调试签名通过 v2/v3 校验。`phase0-preview-artifact.json` 保存包名、签名、字节码、原生库及资源的校验值。`phase0-pixels/api-26` 与 `api-37` 共保存 8 份原始截图、8 份 XML 和两份 `measurements.json`。证据目录的 `phase0-rebuild-preview.ps1 -Project <工作树>/mobile-nsh -Output <新目录>` 可复跑打包、安装和像素检查。

## Phase 1 实际应用与任务流

本阶段的应用入口为 `mobile-nsh/App.tsx`。访客验收包名为 `io.github.pixeval.tests.uicandidate`。该包保留正常服务实现，访客导航不提交账号或执行在线登录。已登录首页另用包名 `io.github.pixeval.tests.uioffline` 及文件响应夹具，两种结果分开记录。

实现检查点为 `a0f13344`。API 26 的第二版候选 APK 为 `phase1-candidate-r2/Pixeval.apk`，SHA-256 为 `445279bb2baac2d57182405120c4689a38dcdcaa0b2a943659cc93c7db9110fe`。在 160 dpi 下，390×844 和 360×800 底栏的左右留白均为 8dp，高度均为 56dp。1024×768 切换为左侧栏。三种尺寸均实测搜索草稿经「搜索 → 更多 → 搜索」保留。详见 `phase1-shell-r2b/api-26/measurements.json` 与同目录 PNG/XML。

API 37 在输入单个字符时曾出现重复，原始失败记录保存在 `phase1-shell-r2b/api-37`。隔离测试等原生输入框获得焦点后逐键输入 `fqXa`，切换后实际值仍为 `fqXa`，见 `phase1-search-ime-r2/api-37`。另一次顶部按钮边界与系统状态栏重叠，已在 `5a04c81a` 调整外壳顶部安全区。

两台模拟器都已核实修正版 `phase1-candidate-r3/Pixeval.apk` 的安装哈希为 `2b67a7b30746395fe5674778e46d3437d9744714a250f4ef4bffa5bb4ff22bc3`。在 390×844、360×800、1024×768 六种设备与尺寸组合中，状态栏均占 y=0…24dp，账号与编辑按钮均占 y=30…74dp。手机底栏左右留白均为 8dp，五项高度均为 56dp，平板侧栏首项从 y=36dp 开始。六组均保留真实搜索框的 `fir`，并验证首页访客快捷入口的 2×2 布局。证据在 `phase1-shell-r3/api-26` 与 `api-37`，每组包含六份 XML、六张截图和对应测量值。

从实际应用打开推荐、进入登录、按两次系统返回的专项也在 API 37 通过，覆盖手机及平板两种尺寸。点击的登录按钮在平板为 296×44dp，在手机为 366×44dp，证据在 `phase1-guest-return-r3b/api-37`。导航 Headless 显式选用 Android 宿主，真实点击登录入口后返回自定义的 Weekly 页，再返回首页，见 `phase1-navigation-headless.log`。API 26 另通过导航编辑恢复、首页卡片拖动与重启持久化、四语入口检查。对应日志为 `phase1-navigation-r2-api26.log`、`phase1-home-editor-r3-api26.log` 和 `phase1-language-r3-api26.log`。

已登录首页使用独立固定传输包 `phase1-offline-r3-rebuild/Pixeval UI Offline Fixture.apk`，安装 SHA-256 为 `98bb48e077902dcbb83e95e5e56b34a98ae8ee020138245492d303c603bcc26f`。手机从同一 `App.tsx` 打开合成账号首页，向左滑到第六张图片 8806，打开详情后返回原滚动位置。六张固定 PNG 均经应用图片管线解码。首尾图像各自的两种标志色占图块面积在 API 26 为 44.1% 与 43.5%，在 API 37 为 33.1% 与 32.5%。`phase1-home-rails/api-26` 与 `api-37` 保存像素、请求记录和原始截图，`phase1-offline-r3-rebuild/transport-separation.json` 记录固定包与正常包的传输隔离和 UI 字节码比较。

相同固定包还在同一进程内验证了合成账号 42 → 44 → 42。账号 42 的草稿 `7` 在普通 Tab 切换后保留。切到账号 44 时输入框为空，输入 `4` 后回到账号 42，输入框也为空。每台设备有六份原生 XML、六张截图和请求记录，见 `phase1-tab-owner-ui-api26.tabs` 与 `phase1-tab-owner-ui-api37.tabs`。复跑时设置 `$env:PIXEVAL_UI_OFFLINE="1"`，执行 `python mobile-nsh/tests/offline_social.py emulator-5594 <新的日志路径.tsv> --tab-owners`，API 37 将 serial 换为 `emulator-5572`。

复跑访客几何时先安装待测 APK，脚本会核对已安装文件的 SHA-256，并在结束时恢复设备几何与字号。示例使用 PowerShell。

```powershell
$proof = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/ui-33d1f6ce"
$env:PIXEVAL_ANDROID_PACKAGE = "io.github.pixeval.tests.uicandidate"
$apk = "$proof/phase1-candidate-r3/Pixeval.apk"
foreach ($serial in "emulator-5594", "emulator-5572") {
    adb -s $serial install -r $apk
    python mobile-nsh/tests/navigation_shell.py $serial --apk $apk --output "$proof/phase1-shell-replay"
}
```

## Phase 2 数据来源与复跑

作品、作者及关联目标的 ID 在 JS 接口使用十进制字符串。详情的收藏和浏览总数也使用字符串，以保留原始 64 位计数。已有卡片排序接口继续接受数值。详情封面使用有效的 Pixiv 预览地址，作者和账号头像按可用尺寸回退，简介经过 NSH 的 HTML 文本解析器。旧账号目录缺少头像时仍能读取，同一账号刷新时缺失头像会保留原先的有效值。

固定响应涵盖大于 `Number.MAX_SAFE_INTEGER` 的 `9007199254740993`、旧数据、缺省字段与无有效图片的情况。桥测试使用临时账号目录与实际 QuickJS 执行环境，调用注册的原生模块并检查 JS 可见的字段。数据均为本地构造。

`phase2-link-details.log`、`phase2-discovery.log` 和 `phase2-native-js-bridge.log` 分别记录上述定向测试。首轮全量运行使用较早的测试二进制，有五个依赖 NSH 语言环境的用例失败，原始记录在 `phase2-full-r1`。详情测试改为初始化真实 NSH Core，桥测试改为通过和产品一致的异步原生模块调用。第二轮全量运行的命令、Git 版本和日志在 `phase2-full-r2`。

两种候选均从 `8f9e7ec4` 的产品输入打包、校验调试签名和 x86_64 ELF 后归档。正常包 `phase2-candidate/Pixeval.apk` 的 SHA-256 为 `4fcfe74f8bb578757735263d91d363b82ab127c8b81d3ca74a3c688c67fc190e`，固定服务包 `phase2-offline/Pixeval UI Offline Fixture.apk` 为 `ea4b6f5e3716823d7de2e4af525a68e9d85f127c56d8eacd5670d5fa10e3332f`。`phase2-offline/frozen-source.json` 记录 1520 个输入，`phase2-reader.d.ts` 保存实际生成的 TS 接口。

双端另安装固定服务包，实际打开 ID 为 `9007199254740993`、带 HTML 简介的作品。文件传输记录得到精确 ID 的 200 响应，作品标题正确显示，返回首页后进程保持。阶段 2 的旧详情界面没有呈现该简介，正文呈现留给阶段 3 验证。`phase2-caption-r1/api-26` 和 `api-37` 保存截图、XML 与请求，复跑入口为 `mobile-nsh/tests/detail_caption.py`。

## Phase 3 浏览与固定图片

发现、搜索、详情、评论/收藏等已有入口均通过实际 App 路由装载。四项 Headless 的命令和结果在 `phase3-headless-r1.log`，包括发现 3 项、搜索 1 项、链接 1 项与作品互动 5 项。列表与详情各有独立图片缓存键。测试把同一张 1600 × 800 源图解码为 256 × 128 的列表图和 1280 × 640 的详情图，完整记录见 `phase3-detail-image.log`。

首轮固定设备验收使用 `a4890a6b` 的完整应用包，SHA-256 为 `72f0f5c20ec9371caa08b8ca29f622eea7b8b6a0cc21c05c4a8b66db88bbe9fb`。应用在无网络的两个 AVD 上打开带唯一图片路径的固定作品与热门标签。API 26 详情封面两种预期颜色各占采样区 45.6% 和 45.5%，API 37 各占 48.4%。网格、双列热门图另有独立的色样与方差断言。程序检查清洗后的 `Sun & rain`、多选语义、触底后的 403 与当前页保留，再点击重试，验证 200 和最后一张新作品。原始输入、UI XML、PNG 与结构化测量值保存在 `phase3-browse-r1/api-26` 和 `phase3-browse-r2/api-37`。

API 37 首轮下拉起点位于两列卡片的间隙，未触发刷新。保留该轮失败记录于 `phase3-browse-r1/api-37`。重跑确认已退出多选、第一张卡完整显示，从卡片内侧下拉，断言恰好新增一条成功刷新请求。该项通过使用原生手势。

`a744c3f4` 补齐旧详情元数据的呈现。缺失新字段时保留原有摘要、个人简介和作者入口。对应 Node 2/2 与真实 App 链接 Headless 1/1 通过。新加的发现回归测试在第二页等待筛选结果时打开第一项、保存收藏、返回列表，再放行第二页。对修复前 `a4890a6b` 运行同一测试，在末次收藏断言失败。对修复后的候选运行完整发现测试，4/4 通过。复跑见 `phase3-bookmark-paging/red.log` 和 `green.log`。

第三版产品源为 `a744c3f4`，候选与固定包均通过签名、x86_64 原生库和已安装哈希检查。正常包与固定包核对了 49 个字节码、DEX 和资源项，差异规则与文件响应传输分别记录在 `phase3-r3-offline/comparison.json` 和 `frozen-source.json`。两端固定包复跑完整浏览流程通过。API 37 的首次滚动遇到 ADB 连接中断，新目录保留完整复跑证据。

| 包 | APK SHA-256 | 本地证据目录 |
|---|---|---|
| 完整实际应用，普通传输 | `0b6b91694e61bc94728986d441629664a210fc6de47dadde060376a84ab2b7af` | `phase3-r3-candidate` |
| 完整实际应用，固定文件传输 | `8ef16fd043e46cd15ae4082431696469c9e444454daeba1d5ac64b596b103925` | `phase3-r3-offline` |
| 独立作品网格组件 | `02c9e511c6324fb563afebf83ac96fd0db06260d9239cee54aef173ab04a9bf9` | `phase3-r2-component` |

选页下载的补充 Headless 测试从实际作品深链进入面板。取消或输入无效页码均未发起入队调用。固定服务收到去重排序后的 `[2,3,4]`，拒绝后可以重试，处理部分回执后只重试未完成的 `[4]`，关闭后回执消失而当前详情保留。该项 1/1，另有两项本地队列文件测试通过，见 `phase3-download-page-sheet-r2.log` 和 `phase3-final-page-selection.log`。

第三版普通包的手机和平板收藏列表在两端均可选中两件作品、旋转并保留选项。另一个 API 37 的搜索流程在 1180 × 820 平板上发现账号页尚在转场时返回会清空背景详情。失败的设备 XML 为 `phase3-r3-links/api-37/1180x820-back-failed.xml`。`e9ab9353` 修复了这种情况，只允许前台浏览器或首页处理返回。`search_pane_back.rs` 的 Android Headless 在三个连续返回中验证账号 → 同一个 16 位 ID 的详情 → 保留输入的搜索分栏 → 首页，1/1 通过，见 `phase3-search-pane-back-r1.log`。

另用第三版等账号页三项控件的几何位置连续两次一致，再按系统返回，仍能复现问题，见 `phase3-r3-stable-account/api-37`。第四版普通包与固定包从修复后的源树 `e9ab9353` 独立生成，分别为 `phase3-r4-candidate/Pixeval.apk`（SHA-256 `f1c1c6bff04494282c5aad4c13d8ddd302c886ae6456874c4732ac1050bf1c17`）和 `phase3-r4-offline/Pixeval UI Offline Fixture.apk`（SHA-256 `30f68434918eb7d233899a3b853be8220e4add42e3c9ebba176b4d397ebaa607`）。API 37 的快速返回复测在新普通包通过，见 `phase3-r4-quick-account/api-37/quick-back.json`。第四版的七项 Rust/Headless 测试目标共 14/14 通过，日志为 `phase3-r4-host.log`。

第四版双端 `work_grid.py --app`、`pixeval_links.py --share-text --search-panes`、`tablet_details.py` 均通过。API 26 和 37 还在本地测试接收器精确读回四类分享链接，分别把插画、小说、作者、系列 URL 粘贴到真实输入框后重新打开。API 26 的扩展筛选发现另一项回归。输入 `fox` 并关闭键盘后，普通触摸排序选项被滚动视图拦截，计数仍为 0。在同一 APK 同一坐标清除焦点作对照，选中与计数均正常。`phase3-r4-search/filter-diagnostic` 和 `unfocused-control` 保存对照。

第五版 `6ee9b9c6` 让底部面板把可处理的触摸交给子控件。普通包 SHA-256 为 `1b4c57c9c65c1a424345201f8520b0d747f190fda0eb96783a0b983662880453`，固定包为 `7145756316d4f3e0620644a16c243cf7fdbee8cf7801abf3a12fd12d261a8305`。API 26 在真实搜索框聚焦且内容为 `fox` 时，程序普通点击「人气」，验证其选中、默认项取消、应用后计数为 1、访客得到会员提示。见 `phase3-r5-search/api-26/result.json` 和同目录截图、原生布局、复跑脚本。第五版相关 Headless 4/4 通过，见 `phase3-r5-sheets-host.log`。

第五版 `nsh check` 退出 0，Node 26/26 通过。两端均在已核验 SHA 的第五版重新跑通真实 `work_grid.py --app`、`pixeval_links.py --share-text` 与 `tablet_details.py`，六组原始证据为 `phase3-r5-{browse,links,tablet}/api-{26,37}`。独立组件在两端用四语切换、旋转、筛选和排序验证已手动追加至 120 项，期间自动追加及刷新次数均为 0，见 `phase3-component/api-{26,37}/component.json`。`phase3-device-status.json` 汇总十项对应 APK、SDK 和测量文件。

在本地 PowerShell 从工作树根目录运行。以下设备命令假设对应的三个已核验 APK 已安装，每次重跑使用新的输出目录。

```powershell
$proof = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/ui-33d1f6ce"
$replay = Join-Path $proof ("replay-browse-" + (Get-Date -Format yyyyMMdd-HHmmss))
$normal = "$proof/phase3-r5-candidate/Pixeval.apk"
$fixed = "$proof/phase3-r5-offline/Pixeval UI Offline Fixture.apk"
$grid = (Get-ChildItem "$proof/phase3-r2-component/*.apk").FullName
cargo test --locked --manifest-path mobile-nsh/native/Cargo.toml --test discovery --test search --test links --test work_activity -- --test-threads=1
foreach ($serial in "emulator-5594", "emulator-5572") {
    $env:PIXEVAL_ANDROID_PACKAGE = "io.github.pixeval.tests.uioffline"
    $env:PIXEVAL_UI_OFFLINE = "1"
    python -X utf8 mobile-nsh/tests/work_grid.py $serial --app --apk $fixed --output "$replay/fixed"
    if ($LASTEXITCODE) { throw "Full-app browse failed on $serial" }
    Remove-Item Env:PIXEVAL_UI_OFFLINE
    $env:PIXEVAL_ANDROID_PACKAGE = "io.github.pixeval.tests.uicandidate"
    python -X utf8 mobile-nsh/tests/pixeval_links.py $serial --share-text --search-panes --outgoing --apk $normal --output "$replay/links"
    if ($LASTEXITCODE) { throw "Link flow failed on $serial" }
    python -X utf8 mobile-nsh/tests/tablet_details.py $serial --apk $normal --output "$replay/tablet"
    if ($LASTEXITCODE) { throw "Tablet detail failed on $serial" }
    python -X utf8 mobile-nsh/tests/work_grid.py $serial --component-package io.github.pixeval.tests.uiworkgrid --languages --apk $grid --output "$replay/component"
    if ($LASTEXITCODE) { throw "Component flow failed on $serial" }
}
```

## Phase 4 阅读与评论

`efc6bca8` 将本地与在线图片阅读器的顶栏、底栏放到全黑画布上层，翻页、选图、模式、分享和更多设置均由原阅读器路由提供。漫画选页面板以缩略图和滑块选择，取消保留当前进度。在一千页测试漫画上，图库回收与锚点、自动播放翻页与后台停止共 2/2 通过，见 `phase4-gallery-r1.log`。小说的五种主题、字号等参数使用原 WebView 排版接口，Android 8 的面板保留在阅读器 Activity。动图有帧滑块、播放暂停和重播。评论列表有头像、日期、媒体选择、字数统计与回复。阶段出口以逐项设备测试结果为准。

图片阅读器、相邻作品与混合文件库 4/4，小说阅读器 3/3，动图 2/2。动图单帧和双倍字号的 320 × 560 布局均包括在内。评论的 Unicode 140/141 边界、未知回执和 4 列媒体定位 Headless 1/1，按账号与回复对象隔离的原生评论测试 5/5。可分别复核 `phase4-image-readers-r2.log`、`phase4-novel-headless-r2.log`、`phase4-ugoira-headless.log`、`phase4-comments-r2.log` 与 `phase4-comments-native.log`。

普通包为 `phase4-r1-candidate/Pixeval.apk`，SHA-256 `50c790480e216b5b01706150afbda002c32a08cf76b33a834b7c8cff365024d3`。固定包为 `phase4-r1-offline/Pixeval UI Offline Fixture.apk`，SHA-256 `ea62f07c112e23b743fbf08bb1e9325e14c42dfba1c0c02ce2f3ddd982682041`。两端均验证安装哈希。API 26 首次运行已从完整固定应用显示行内表情及贴纸，像素与输入相符，实际记录两次写入和三次读取（首次加载及两次刷新）；固定小说成功恢复第 2 页，发送一次第 3 页进度，并前后切换相邻篇目。设备报告保存在 `phase4-r1-device/api-26`。

API 26 的七项 R1 任务均已在真实应用入口通过。漫画画布的三次可见边界为 `[0,0,720,1184]`，中央 240×240 样本与其中 96×96 核心在显隐前后均为零像素变化。75 章 EPUB 的 20 轮测试记录 416 帧，p95 68.01 ms，PSS 峰值 118,356 KiB。旧签名构件的历史记录为 44.40 ms 与 111,904 KiB。两次使用不同 AVD 实例，此处只记录差值；Phase 6 的同机复测单列。API 26 的系统未提供逐帧截止时间。

API 37 的 R1 已通过小说 1.0×、2.0× 字号、固定评论与三次动图重开。两端的 R1 无障碍树还显示，44dp 拖动轨道内部实际获得焦点的 SeekBar 在动图仅 20×4dp，在小说设置仅 20×8dp。API 26 与 37 的小说工具栏分别多加了 48dp、24dp 系统底部留白。`9ae4b48f` 调整三个阅读场景的滑块，并在 Android 的小说页只应用一次系统底部避让。两种字号和两端设备的 R2 验证会记录实际焦点尺寸与末行边距。原始小尺寸保存在 `phase4-slider-before.json` 以及 R1 的 XML。

### 在两台模拟器复跑 Phase 4 的七项用例

使用 `bc62ae25` 的验收脚本和上述两个 R1 APK，在工作树根目录的 PowerShell 中运行。两台专用 AVD 需已安装 R1 双包，ADB 以 root 身份连接，TalkBack 使用「环境」一节所列版本。入口逐项核对实际安装包的 SHA-256，并确认该应用 UID 的 IPv4、IPv6 出站规则均已生效。五项普通包用例读取本地文件，`comments` 和 `online-novel` 使用固定响应与合成账号。

```powershell
$proof = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/ui-33d1f6ce"
$python = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/m6-a0637ee5/tools-venv/Scripts/python.exe"
$normal = "$proof/phase4-r1-candidate/Pixeval.apk"
$fixed = "$proof/phase4-r1-offline/Pixeval UI Offline Fixture.apk"
$replay = Join-Path $proof ("phase4-r1-replay-" + (Get-Date -Format yyyyMMdd-HHmmss-fff))
New-Item -ItemType Directory -Path $replay -ErrorAction Stop | Out-Null
& $python -c 'import sys; sys.exit(0 if __debug__ else 1)'
if ($LASTEXITCODE -ne 0) { throw 'Python assertions must be enabled' }
$failed = @()
foreach ($serial in 'emulator-5594', 'emulator-5572') {
    foreach ($caseName in 'canvas', 'chapters', 'text-scale', 'talkback', 'ugoira', 'comments', 'online-novel') {
        $apk = if ($caseName -in 'comments', 'online-novel') { $fixed } else { $normal }
        & $python -B -X utf8 -u mobile-nsh/tests/reader_acceptance.py $serial $caseName --apk $apk --output $replay *> "$replay/$serial-$caseName.log"
        if ($LASTEXITCODE -ne 0) { $failed += "$serial/$caseName" }
    }
}
if ($failed.Count) { throw "Failed cases in $replay — $($failed -join ', ')" }
```

`canvas` 在本地四分色漫画上依次显示、隐藏、恢复工具栏，逐次比对画布边界、中心区域及其中央 96×96 像素。`chapters` 对 75 章 EPUB 执行 10 次切章和 10 次取消，逐轮比较正文像素，并记录帧时间。`text-scale` 分别在 390×844、1.0× 和 2.0× 字号下核对四个工具栏按钮与正文的边界，并打开排版检查五个主题及三个滑块。`talkback` 验证已绑定的系统服务、无障碍焦点、翻页、目录选章和返回。`ugoira` 检查实际帧色、进度操作、控件边界和坏帧恢复。两项固定服务用例另外保存评论媒体像素、头像位置或阅读进度与相邻篇目的请求记录。

每台设备每项都应有 `api-<SDK>/<case>/result.json`，并单独核对 `status`、包名与哈希。单项重试写入 `-attempt-2` 等新目录；入口在身份校验阶段报错时，外层的 `<serial>-<case>.log` 仍保留错误。R1 的 `api-26/canvas` 首轮四分色采样失败，`api-26/talkback` 与 `api-26/text-scale` 首轮遇到 ADB 错误。后续结果须同时保留这些首轮记录。

### R2 的滑块与在线漫画复跑

`e8ad86e7` 的设备脚本对 Android 原生 `SeekBar` 的焦点边界和显示值取证。API 37 在旧 R1 上执行增强版漫画脚本时，中心像素比较通过，页码滑块实测 10×8dp，断言失败的 XML、截图和 JSON 均保存在 `phase4-r1-device/api-37/canvas`。R2 的两端均将相同位置的焦点扩大到 44×44dp，取消与应用操作分别按实际页面颜色确认。小说工具栏的末行至底边在两端 1.0× 字号下均为 4dp，API 26 的 2.0× 也是 4dp。

R2 普通包为 `phase4-r2-candidate/Pixeval.apk`，SHA-256 `e761c2c62574e5d6f9beb8f9bf0a0b44216d277aca752947a413bf97c8a2eeeb`。固定包为 `phase4-r2-offline/Pixeval UI Offline Fixture.apk`，SHA-256 `38c085e6d4eb375c1b9df45083988db51eb7f7f6971a263e50486068e7ab3e6b`。`phase4-r2-normal-inputs.json` 登记冻结源码，`phase4-r2-frozen-nsh-check.log` 登记编译检查，设备每次运行还会比对已装 APK 的 SHA-256。下例使用已装这两个测试包的专用 AVD，从工作树根目录运行。独立的在线漫画脚本进入实际推荐和详情页，使用具有三个不同四色图案的文件服务响应，逐张验证切换、选页、分享面板及返回。

```powershell
$proof = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/ui-33d1f6ce"
$python = "$env:LOCALAPPDATA/PixevalNshValidation/evidence/m6-a0637ee5/tools-venv/Scripts/python.exe"
$normal = "$proof/phase4-r2-candidate/Pixeval.apk"
$fixed = "$proof/phase4-r2-offline/Pixeval UI Offline Fixture.apk"
$out = Join-Path $proof ("phase4-r2-replay-" + (Get-Date -Format yyyyMMdd-HHmmss-fff))
foreach ($serial in 'emulator-5594', 'emulator-5572') {
    foreach ($test in 'canvas', 'text-scale', 'ugoira') {
        & $python -B -X utf8 mobile-nsh/tests/reader_acceptance.py $serial $test --apk $normal --output $out
        if ($LASTEXITCODE) { throw "$serial $test failed" }
    }
    & $python -B -X utf8 mobile-nsh/tests/online_reader.py $serial --apk $fixed --output $out
    if ($LASTEXITCODE) { throw "$serial online manga failed" }
}
```

### Phase 4 出口

两端各八项实际应用任务均有通过记录。`phase4-effective-gates.json` 逐项给出包哈希、设备、结果路径和测量值，`check-phase4-gates.py` 可由原始结果重新计算。API 26 在第二版上另外完整重跑七项及三页在线漫画，全部通过。API 37 的第二版通过漫画选页、两个字号的八次滑块焦点、三页在线漫画，另在全新同版本 x86_64 备用 AVD `emulator-5600` 用同哈希候选包通过完整动图测试。197/240 帧和 240/240 帧的焦点均为 44×44dp，三次开关、错误文件和同进程恢复均通过。两端两个字号的小说工具栏末行边距均为 4dp。普通包的章节、TalkBack，以及固定包的评论和小说任务在原 API 37 AVD 上也有 R1 记录。固定评论头像的预期色覆盖 API 26 的 38.97% 与 API 37 的 39.26%。

R2 冻结源完整 Rust 与 Headless 为 110/110，32 个目标无遗漏，退出码 0。Node 检查 26/26，TypeScript 与固定 NSH 编译均成功。完整输出见 `phase4-r2-full-native/test-results.json` 与 `phase4-r2-node.log`。API 37 的 R1 切章 455 帧、p95 87.43 ms、175 帧错过期限（38.5%），API 26 的 R2 切章 339 帧、p95 131.51 ms。二者采样时宿主还有并行工作，两次均保留原始计数。Phase 6 的同机性能比较尚待执行。

## Phase 5 下载、工具与设置

本地实现检查点为 `c6fe97d0`（布局编辑器）和 `c216a6ad`（下载、书架、订阅、以图搜图、设置及账号），`98ca4ddb` 补齐了真实下载状态筛选。下载任务直接使用底层状态与进度，未知进度有单独呈现。以图搜图在后台生成最长边 192 像素的预览，保留原图用于用户主动发起的检索。导航和首页均有手柄、菜单内的移动命令及布局文件操作区。帮助和关于可以用分段控件切换，账号的 AI 选项在读取相应档案后展示系统开关。

严格静态检查 `$env:PIXEVAL_STRICT_UI='1'; node --test mobile-nsh/tests/*.test.mjs` 26/26 通过，业务屏幕的裸 Button/Input 为零。账号、屏蔽、帮助与关于的 Headless 4/4，首次缓存、下载设置、请求参数及配置迁移 4/4。日志为 `phase5-r1-node.log`、`phase5-account-help-headless-r1.log` 和 `phase5-settings-host-r1.log`。设备入口 `settings_acceptance.py` 已在 `09c3a209` 登记 15 项。双端设备验收及阶段出口尚在执行。

Phase 5 的普通包 R1 SHA-256 为 `29356e9c99e72ee8e7420d4a47ecbc2b54d495cc69e6777243dfcb73b270aad9`，包内 ELF 为 `96ae48eb1893bea9ec9bbef459c3a7129bb8b66dd8f6d347d35de68307b3b559`。冻结构建记录在 `phase5-r1-candidate` 与 `phase5-r1-frozen-nsh-check.log`。下载任务的 50% 事件、未知长度的本地 HTTP 分块传输、最终 100% 和实际文件字节均由真实队列确认。最新订阅用例验证修改来源后保留旧文件夹，折叠后隐藏，再展开后找回成品。另有两项布局重排和导航恢复、图片选择失败后保留预览的覆盖。详见 `phase5-queue-unknown-length.log`、`phase5-subscriptions-host-r2.log`、`phase5-editors-headless-r2.log` 和 `phase5-image-clipboard-host-r2.log`。新增的外部剪贴板场景使双端各有 16 项。

API 26 的切章诊断以相同私有包名交替安装 Phase 3 R5（A）和 Phase 4 R2（B），每轮执行同一份 75 章 EPUB 的 20 次操作。顺序 A/B/B/A 的 p95 为 78.38、476.45、236.93、155.30 ms，宿主 CPU 中位数分别为 80.00%、93.55%、98.45%、87.15%。两次 B 运行的宿主最低可用内存为 141 和 191 MiB，两次 A 运行分别为 16,595 和 21,013 MiB。四次操作结果正确，阶段验收尚不能据此确认性能无回退。`phase4-chapter-abba-20261202-052519/comparison.md` 保留安装哈希、原始采样、三项动画倍率及最终恢复记录。

R1 固定服务包 SHA-256 为 `6a15f3f26709f8a86cdb9d54f9a22e6682a4be7a890be52ccd76b2b0c13d6f2b`。Android 通过系统选择器与隔离的剪贴板发送器取图，服务响应由本地固定数据提供。最新 Headless 四项设置用例也通过，并核对了开关持久化值与迁移预览中的敏感项省略。API 26 的两项首次观察发现通用双段翻译模板误读设置项。修正后，对照首轮保存的原始 Android XML，已核实漫画格式 CBZ 和请求间隔 1200；设备完整重跑另行归档。

R2 的冻结产品提交为 `75725e81`。普通包 SHA-256 为 `034d2862b97fa8745b26d89ddcb1c7afbffad7aacd67aec275d406530566f7a3`，包内 ELF 为 `95e7e1eb80e7184ee5c419c887d07d4ac754e0db8da2cfc824ee1c60df919f56`。固定服务包 SHA-256 为 `9fe8f53054ce82e2b68c5e334b872e0462e59ab52b442c76b2b607308fdd19eb`，包内 ELF 为 `ef8df6f37fab592d414b3428dbbdaa402a1d269683ed1b0bfb09fd0d074b195c`。R2 的队列文件、系统选图、外部剪贴板和固定检索四项在两端分别重跑。`phase5-device-status.json` 索引每项的实装摘要和最新有效尝试。

关于、帮助、屏蔽作者和固定账号的双端验收均已完成。帮助页用四语选中态、重启、正文与原生热区共同验证，最小热区为 44dp。在两种系统上添加并重启后，屏蔽名单完整保留 UID `9007199254740993`，删除后为空。在固定服务账号与主页的截图中，头像标志色分别占取样区域 76.92%/77.14%（API 26）和 77.43%/77.57%（API 37）；AI 原生开关依次读回打开、关闭、重开资料后仍关闭。两端固定订阅连续同步的新增数均为 1、1、0。

在 API 26 上，R2 首次点按完整可见的「已暂停」筛选时只清除了搜索框焦点。键盘在点按前后均已关闭。在 `phase5-r2-device/api-26/emulator-5594/queue-chip-focus` 记录的同一点 (249, 330)，第一次点按后任务仍显示，第二次才真正选中。修复 `4a6808d8` 让横向筛选栏直接处理这次点击。R3 普通包 SHA-256 为 `35c96b4dbf7d24d29c9f0756bf4fd9c78731622a6be8a93123c65282824ea322`，固定服务包为 `6f74b23f3e8e27f5b7881b63cb8340ad2f2e3fab0f542b9e693544938d9980ac`。R3 改动只涉及队列筛选栏，三项以图搜图使用 R2 的双端通过结果。队列出口要求 R3 的单次点按、选中态、成品文件和任务流均通过。

Phase 5 出口于 2026-12-01 22:04 UTC 核验。R3 应用在两端一次点击即选中已暂停、排队中和处理中三项，无匹配任务时可退出多选，切回已完成后能选择完整相对路径。取消删除保留文件，确认时只删除选中的那一个，相邻文件、下载历史与原作入口均保留。API 26 的最终原件为 `phase5-r3-device/api-26/emulator-5594/queue-files-attempt-2`；API 37 为 `phase5-r3-device/api-37/emulator-5572/queue-files`。双端每项都有带包摘要与实际退出状态的记录。严格 Node 26/26、工作树 `nsh check` 和使用本次生成绑定的 `tsc --noEmit` 均以 0 退出。初次对旧生成绑定运行 TypeScript 所得的 pasteClipboard 缺失诊断亦保留于 `phase5-r3-tsc.log`，生成后同一命令的结果见 `phase5-r3-generated-tsc.log`。

### 在两台模拟器复跑 Phase 5

命令从本工作树根目录运行，每台 AVD 使用自己的 Android 用户数据。每项用例核对 SDK、x86_64 ABI、包名、实装 APK 的 SHA-256 和应用 UID 的 IPv4/IPv6 拒绝规则。脚本按次保存命令、通行或失败状态、PNG、原生树及适用的服务请求记录。同一目录重跑会增加 attempt，保留历史尝试。

```powershell
$proof = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/ui-33d1f6ce'
$normal = Join-Path $proof 'phase5-r3-candidate/Pixeval.apk'
$fixed = Join-Path $proof 'phase5-r3-offline/Pixeval UI Offline Fixture.apk'
$out = Join-Path $proof ('phase5-repeat-' + (Get-Date -Format yyyyMMdd-HHmmss))
foreach ($serial in 'emulator-5594', 'emulator-5572') {
    adb -s $serial root
    adb -s $serial wait-for-device
    adb -s $serial install -r $normal
    adb -s $serial install -r $fixed
    foreach ($group in 'flows', 'settings') {
        python -B -X utf8 mobile-nsh/tests/settings_acceptance.py $serial --group $group --normal-apk $normal --fixed-apk $fixed --output $out
        if ($LASTEXITCODE) { throw "Inspect the failed $serial $group attempt in $out" }
    }
}
```

## Phase 6 综合门禁

首版 R1 的产品输入冻结于 `ae787096`。工作树里 `ui_quality_audit.py SERIAL` 是矩阵和任务流的统一入口。菜单与带边框输入框按 Android 实际接收操作的子节点量取热区；收藏/关注按服务确认状态读取真实按钮的 selected 属性。双端各 18 个系统配置，每个配置分别进入普通访客应用和固定服务应用。前者量取表面、字体与图标的原始像素，后者进入作品流、高清详情和热门标签，并保存实际文件服务请求。Android 8 的物理截图可能带缩放和留黑，验收按系统公布的视口映射坐标。

| R1 候选 | 测试包名 | APK SHA-256 |
| --- | --- | --- |
| 正常服务客户端，验收时使用无账号本地访客 | `io.github.pixeval.tests.uicandidate` | `da79b10d6ba1d42d960a46e247f788197b6b48fb17110ab21007d3e7bc2887c7` |
| 固定服务客户端，合成账号与文件响应 | `io.github.pixeval.tests.uioffline` | `466843d8102081d1e953b572bbd3bad92e7cc09699984a2fbeef6d77f7742925` |

两种候选的签名、x86_64 ELF、构建日志分别见 `phase6-r1-candidate`、`phase6-r1-offline`。49 项规范化后的打包输入相符。R1 的 Native Shell 检查和 Node 26 项均通过。控制组 R3 在 Android 8 小屏和 Android 17 平板复现了菜单真实热区不足 44dp 与关系按钮状态错误，原始记录位于 `phase6-pilot-matrix`。正式 R1 的每个配置独立留在 `phase6-r1-matrix`。两个 API 的切章初次对照均在 Android 文件选择器找书阶段退出，尚未取得用于比较的帧时。

12 月 2 日续测采用 `da5e2847` 的文件选择器、应用 UID 防火墙验证和旧版导航。通过系统文档选择器打开的 75 章 EPUB 逐次换用独有文件名，文件内容 SHA-256 固定为 `6b157da949c8da8376a2917711bba611276c077c463729b9f7d07b6468f8f612`。API 26 实测第 2 章的阅读位置在关闭目录、重复选择、旋转和重启进程后均可恢复。该端的正式作品流、系统主题、四语导航和真实 TalkBack 均通过。另从实际应用打开了六类本地文件，全部渲染正确，最大返回偏移为 0 px。原始记录在 `phase6-r1-regressions`、`phase6-chapters-smoke` 和 `phase6-mixed-smoke`。独立执行 `tsc -p mobile-nsh/tsconfig.json --noEmit` 退出 0。

性能对照 A 使用原始计划提交 `33d1f6ce` 的产品源码重新构建。A 与 R1 正常服务候选使用相同的隔离包名、x86_64 ABI 和本地签名。A 的 APK SHA-256 为 `2c8bc69ef8b1e111fd9baba3cbe29412ac1838ec00e3f15a094374ed06fa6966`。源文件清单、签名、与此前归档产物的输入对照见 `phase6-pre-ui-candidate`。旧版导航仅在设备安装摘要与这份历史对照相符时启用。

API 26 的 1024×768、2.0× 字号场景给出了 R1 的产品失败证据。系统预留底部 48px，应用可见底边为 y=720，内容布局却延伸到 y=768。搜索页已经滚到尽头，两张 128dp 热门卡各只露出 96dp。坐标和窗口层级见 `phase6-api26-trending-scroll-20261202-014038`。R2 在侧栏旁的内容区使用系统底部安全距离。设备脚本要求在截图对应的 UI 树中完整看到两张卡片，也会把滚出滚动区的操作按钮重新滚入、量取两维热区、点击并恢复滚动位置。固定应用另逐个检查五个导航 SVG 的像素方差。

R1 锁定 Cargo 全量首次为 109 通过、2 失败。Windows 单独复跑同一文件替换测试 20/20 通过，受控的文件共享句柄 4/4 复现原错误。阅读器测试另有一次在模式面板退出过程中发送返回，复跑时通过。第二次全量为 110 通过、1 失败，侧栏容器已出现，异步导航项尚未加载。提交 `ce308d39` 分别等待真实面板消失和搜索入口就绪。原始失败与诊断在 `phase6-r1-full-native`、`phase6-r1-full-native-attempt2`；R2 全量使用独立的 `phase6-r2-full-native`。

### R2 当前候选与实测

| 安装包 | SHA-256 |
| --- | --- |
| `phase6-r2-candidate/Pixeval.apk`，正常服务，验收使用访客及本地文件 | `90b5fb7387da364cadbe0cde85bba1a4ce6e58d245921f6e3eeee6400b859b00` |
| `phase6-r2-offline/Pixeval UI Offline Fixture.apk`，专用固定服务与合成账号 | `3f1ed8832546ba2cf11b20c66c3b258ccf099195fa7ab6a12a9489f94f7dbc33` |

两包都从 `9423f7dd` 构建，通过 v2/v3 签名检查。相对于 R1，产品源码仅变动 `App.tsx` 的宽屏安全距离，ELF 与 DEX 在各自的普通和固定版本中逐字节相同。API 26 原失败场景现量得两张卡分别为 `[112,576][252,704]`、`[260,576][400,704]`，距系统导航栏上沿 16dp。前后截图、XML 及哈希见 `phase6-api26-tablet-clipping-comparison.json`。

冻结树的 `nsh check` 退出 0，6 个警告；Node 26/26 通过。在原始冻结目录打包生成类型后，独立 TypeScript 6.0.2 退出 0（生成前那次退出 2，两个结果均保存）。R2 第一次 Cargo 全量发现详情菜单尚在关闭时收到了第二次系统返回；`4f031d80` 等待该菜单消失。随后同一条锁定全量命令退出 0，34 个目标、111 项通过、0 失败、0 个预期目标缺失。原始结果位于 `phase6-r2-full-native-attempt2/test-results.json`。

| R2 正式设备证据 | API 26 | API 37 |
| --- | ---: | ---: |
| 尺寸、字号、明暗组合（每组含正常/固定两个入口） | 18/18 | 18/18 |
| 原始 PNG / 无障碍 XML | 302 / 230 | 326 / 254 |
| 可见节点 / 可点击节点 / 滚入后重测 | 7,730 / 1,034 / 38 | 7,836 / 1,068 / 62 |
| 实测最小热区 / 手机底栏最小屏边距 | 44dp / 8dp | 44dp / 8dp |
| 访客文字 / 图标最低实测对比度 | 5.197 / 5.243 | 6.458 / 5.239 |
| 固定应用五个导航 SVG 的最小最大通道方差（门槛 400） | 890.946 | 1,130.087 |
| 固定作品流、系统主题、四语导航、真实 TalkBack | 4/4 | 4/4 |

两端固定场景的作品流、详情、热门标签和导航图标都按原始截图重新裁切并验算。36 组固定应用分别打开关注与收藏编辑面板并按系统返回关闭，复核原生 selected 值及关闭后的视口位置。原始截屏和树见 `phase6-r2-matrix`，逐项索引见 `phase6-r2-geometry-summary.json`、`phase6-r2-guest-colors/verified-visual-summary.json` 及 `phase6-r2-regressions/eight-functional-guards.json`。SDK 37 的系统颜色随 AVD 配色，Search 的已选墨色面积在浅→深→浅时为 658→666→658 个像素；SDK 26 为 667→693→667。两台在矩阵结束后逐项还原了原有显示设置。

从工作树根目录运行下列命令。每台 AVD 使用隔离的测试包，安装后入口会核对实装 SHA。默认运行包含冷/暖共 180 次混合阅读。可使用 `--layer matrix`、`--layer regressions --regression chapters mixed-flow` 分时执行，将性能组留在主机空闲时。`--resume` 会核对脚本和 APK 摘要后继续已有通过项。

```powershell
$proof = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/ui-33d1f6ce'
$normal = Join-Path $proof 'phase6-r2-candidate/Pixeval.apk'
$fixed = Join-Path $proof 'phase6-r2-offline/Pixeval UI Offline Fixture.apk'
$out = Join-Path $proof ('phase6-repeat-' + (Get-Date -Format yyyyMMdd-HHmmss))
foreach ($serial in 'emulator-5594', 'emulator-5572') {
    adb -s $serial root
    adb -s $serial wait-for-device
    adb -s $serial install -r $normal
    adb -s $serial install -r $fixed
    python -B -X utf8 mobile-nsh/tests/ui_quality_audit.py $serial --normal-apk $normal --fixed-apk $fixed --output $out --resume
    if ($LASTEXITCODE) { throw "Inspect $serial results in $out" }
}
```

### 同设备的性能对照

本轮在两台主模拟器上串行采样。每台先核对已装的 R2，再跑候选的 20 轮目录操作和 180 次混合阅读，随后在同一设备按 A、B、B、A 切换历史包和候选包复测目录，最后用 A 跑相同的 180 次混合阅读，恢复实装的 B。各次操作保存包哈希、应用 UID 双栈隔离、原生帧统计、应用 PSS 和宿主 CPU/内存时间序列。`--only` 可定向执行其中一项，`--repeat` 新建独立尝试。正式采样期间只让一台模拟器执行这些任务。

```powershell
$proof = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/ui-33d1f6ce'
$py = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/m6-a0637ee5/tools-venv/Scripts/python.exe'
foreach ($serial in 'emulator-5594', 'emulator-5572') {
    & $py -B -X utf8 -u "$proof/phase6-formal-performance.py" --repo (Get-Location).Path --serial $serial --candidate phase6-r2
    if ($LASTEXITCODE) { throw "Inspect the $serial formal measurement attempt" }
}
& $py -B "$proof/evaluate-ui-performance.py" --build phase6-r2
& $py -B "$proof/phase6-gate-report.py" $proof --build phase6-r2
```

在正式采样前确定比较规则。目录比较 p95 和峰值 PSS；混合阅读分别比较冷/暖的 p95、阅读器峰值和返回首页 10 秒的 PSS。逐对报告实测变化，候选中位数须落在对应原版实测上界内；全部配对同向升高的指标列入复查。单次冷组逐对比较，额外复测须给 A、B 成对补充并保留早先测量。原有准确性、锚点与暖组第 3–5 遍首页 PSS 波动 ≤4,096 KiB 仍单独判定。API 26 的帧统计不提供逐帧 Deadline，其可测字段与 API 37 分开记录。

### R2 同机性能实测

API 26 的切章 A/B/B/A 四轮各完成 20 次真实 EPUB 目录操作。按运行顺序，p95 为 44.39、45.48、47.73、47.83 ms，峰值 PSS 为 118,011、123,861、124,682、118,120 KiB。候选的 p95 中位数 46.605 ms 落在原版范围内。峰值 PSS 中位数由 118,065.5 升至 124,271.5 KiB，高出 6,206 KiB，超出原版两次测量。完整分组见 `phase6-r2-formal-perf-emulator-5594/chapters-abba` 的 comparison.json。

同一台设备的 R2 混合阅读完成一次冷组和八次暖组，共 180 次进入实际阅读器，错绘 0 次，最大返回锚点偏差 0 px，暖组第 3–5 遍回首页 10 秒的 PSS 极差 1,504 KiB。单次冷组原版与候选的 p95 为 35.60 和 43.13 ms，阅读器峰值为 140,622 和 148,290 KiB，回首页 10 秒为 133,239 和 138,974 KiB。按采样前登记的规则，三项均回退。担任历史对照的正常服务 APK 使用相同包名、设备与数据，其冷组及八轮暖组独立归档在 `phase6-r2-formal-perf-emulator-5594/a-mixed`。

在冷组清过缓存后，回首页 10 秒时原版与候选分别保留 79、197 个原生 View，Native Heap 的 PSS 差为 7,116 KiB。独立重启的第一遍暖组在访问任何其它标签前分别有 79、113 个 View，结束后仍各为 79、113 个。这些观测将原生视图数量和内存开销分开记录，当前数据不足以把全部差值归于某个组件。API 37 的同机串行对照及候选修复另行记录。

#### API 26 完整对照

原版与候选各跑完一次冷组、八次暖组，共 360 次阅读。两包均通过像素正确性和返回锚点检查，暖组第 3–5 遍回首页 PSS 极差分别为 2,309、1,504 KiB。切章 p95 通过。另七项在本轮同机比较中未通过。

| 测量项 | 原版 A | R2 B | 单位 |
|---|---:|---:|---|
| 切章峰值 PSS，中位 | 118,065.5 | 124,271.5 | KiB |
| 混合阅读冷组 p95 | 35.60 | 43.13 | ms |
| 混合阅读暖组 p95，中位 | 25.740 | 29.415 | ms |
| 冷组阅读器峰值 PSS | 140,622 | 148,290 | KiB |
| 暖组阅读器峰值 PSS，中位 | 149,061.5 | 152,931 | KiB |
| 冷组返回首页 10 秒 PSS | 133,239 | 138,974 | KiB |
| 暖组返回首页 10 秒 PSS，中位 | 138,933.5 | 140,723 | KiB |

暖组 p95 中位低于原版最慢的一遍，但八次逐对测量均比对应原版慢，按预先登记的规则判为回退。完整样本和每对差值见 `phase6-r2-performance-verdict.json`。测试结束已恢复实装 R2 正常服务候选，API 37 随后开始同样的独占测量。

R3 修复试验当前源为 `32fbe609`。分步提交 `85385e91` 保存每个资料下闲置静态标签的滚动位置并释放展示树，`f39e5b53` 简化纯标题组件并延迟选页索引，`32fbe609` 在首次打开原生底部面板时才创建控制器。为这三项修改新增了标签往返、目录、跨资料搜索草稿和原生面板复开检查。实际候选 APK 及设备结果须与该源单独核对。

#### API 37 切章对照与 R2 混合组

API 37 的 R2 正常服务包在本地生成的 1,000 件媒体上完成 180 次混合阅读，错绘 0 次、返回偏移 0 px。冷组 p95 为 38.14 ms，阅读器峰值 PSS 为 204,774 KiB，回首页 10 秒为 194,534 KiB。第 3–5 遍暖组的首页 PSS 极差为 482 KiB，第 6–8 遍为 1,956 KiB。

在 API 37 的同机 A/B/B/A 切章中，p95 依次为 35.47、36.12、36.17、36.10 ms。R2 中位数 36.145 ms，高于原版上界 36.10 ms，且两次配对都较慢。峰值 PSS 为 152,130、159,792、159,741、151,881 KiB，中位数由 152,005.5 升到 159,766.5 KiB。四轮实测错过期限的帧数/总帧数为 109/455、117/481、116/477、99/452。两项无回退比较均未通过。每轮安装与恢复回执、帧时间和 PSS 存在 `phase6-r2-formal-perf-emulator-5572/chapters-abba`。同机原版的 180 次混合阅读单独归档。

#### R2 双端最终性能判定

两台设备都完成了候选单独切章、候选混合、同机 A/B/B/A 切章和原版混合四项采集，并恢复实装 R2。每台设备各版本均完成 20 次冷组和 8×20 次暖组，双端共 720 次混合阅读。两版都通过错绘、返回锚点和暖组第 3–5 遍稳定性检查。非性能的全部门禁通过。R2 在两端各有七项性能比较回退，阶段 6 综合门禁未通过。

| API 37 混合阅读 | 原版 A | R2 B | 预登记判定 |
|---|---:|---:|---|
| 冷组 p95，ms | 34.88 | 38.14 | 回退 |
| 暖组 p95 中位，ms | 29.680 | 34.135 | 通过 |
| 冷组阅读器峰值 PSS，KiB | 194,823 | 204,774 | 回退 |
| 暖组阅读器峰值 PSS 中位，KiB | 196,507 | 205,322.5 | 回退 |
| 冷组回首页 10 秒 PSS，KiB | 185,242 | 194,534 | 回退 |
| 暖组回首页 10 秒 PSS 中位，KiB | 186,770 | 193,462 | 回退 |

API 37 暖组 p95 的候选中位落在原版实测范围内，且存在逐对改善，符合采样前的规则。暖组第 3–5 遍首页内存极差为原版 677 KiB、R2 482 KiB。该机的两个切章指标均回退。API 26 的对应表及规则在上文。完整判定 `phase6-r2-performance-verdict.json` 两台设备的 pending 和 errors 均为空；`phase6-r2-gate-status.json` 可复查每个大项的采集回执与总判定。

### R3 修复候选与首轮验证

R2 的 API 26 八点内存诊断显示，候选在访客首页已比基线多 5,103 KiB，未打开目录的阅读器多 6,668 KiB，第 20 轮后多 6,746 KiB。目录关闭后，两版各自恢复到打开前的 View 数量，均保留一个 WebView。此差额在阅读器建立之后仅再扩大 78 KiB。16 份 `smaps_rollup` 读取失败，可核验数据为 dumpsys 分类 PSS、进程 RSS 与原生树。原始结果及逐点对照在 `phase6-r2-reader-memory-emulator-5594/attempt-20261202T050834-7d9dbd2e`。

R3 源提交 `32fbe6096219ad532bd93b2948491e5383c1f9e9`。两份 APK 共用实际 App.tsx 入口，其字节码、资源与 DEX 的 49 项比较全部相同。运行时传输与测试包名按下表区分，两包均为本地开发签名。

| R3 包 | SHA-256 | 覆盖 |
|---|---|---|
| `phase6-r3-candidate/Pixeval.apk` | `b3d6c2a1e270d0d73ab531b3991a9cd536a03c69b1ec0f032f4262bc66a690ff` | 正常服务客户端，自动验证采用访客和本地媒体，专用 UID 双栈阻断 |
| `phase6-r3-offline/Pixeval UI Offline Fixture.apk` | `a67112ef22d1cc5585efc9594b4efe5d7d2ba6f581e23f588304b2697a39a0d3` | 文件传输固定服务，使用合成资料 42/44 |

固定 NSH check 与打包通过，有 6 项既有警告。打包后重核输入与生成声明，Node 26/26，独立 TypeScript 退出码 0。全量 locked Cargo + Headless 在 34 个目标共 111/111，缺失 0；首次开启与重开 Sheet 的两项独立 Headless 检查也通过。`phase6-r3-frozen-host-sheet-20261202T051725132Z.json`、`phase6-r3-full-native/test-results.json` 和 `phase6-r3-artifacts.json` 记录输入、命令、签名、结果与哈希。

两台 R3 实机入口各归档 57 张 PNG 和 55 份无障碍树，均通过访客/固定两组。320×500dp、2.0× 字号下，访客首页、下载和更多滚动后跨标签，按同一可访问标识核对原生上下边界。两次 Android Back 后复查“设置”和“更多”。固定账号另验证横向第六张真实绘制的预览图及 42/44 搜索草稿隔离。API 26 的访客三处实际滚动为 49/49/51 px，返程位移均为 0。API 37 第一次因 ADB 5037 短断在设置旋转时失败，日志和回滚留存，第二次从独立目录完整通过。两边初始显示、固定账号和双栈规则恢复后，均实装 R3。详见 `phase6-first-round/phase6-r3`。双端视觉矩阵、四项非性能用例和 R3 自身的定量性能结果单独登记。

#### R3 双端矩阵与任务流

两包在 API 26 和 API 37 上各自跑完三种视口、三档字号、两种主题，共 72 次正式入口验证。成功选中的矩阵证据为 621 张截图和 477 份原生树。另存两次 API 26 只读 ADB 查询返回 255 的原件，两组只重跑失败场景，结尾均恢复设备设置。

| 实测 | API 26 | API 37 |
|---|---:|---:|
| 可见原生节点 | 7,506 | 7,612 |
| 可点击控件 / 滚入后再测 | 1,034 / 34 | 1,068 / 58 |
| 最小热区 / 底栏端点间距 | 44 / 8 dp | 44 / 8 dp |
| 正文 / 图标的最小核心笔画对比 | 4.504 / 3.012 | 4.528 / 3.031 |
| 正文 / 图标的第 90 百分位笔画测量最小值 | 5.197 / 5.243 | 6.458 / 5.239 |
| 固定素材 / 图标采样区域 | 72 / 90 | 72 / 90 |
| 真实点击关系编辑器再返回，选中及锚点复核 | 36 | 36 |

原生导航标签在三档字号的高度均为 16/24/32 px。热门卡完整可见高度最低 128dp。独立重放的 144 对主 PNG/XML、包及脚本哈希见 `phase6-r3-visual-replay/attempt-20261202T052631.764793Z-48c6b5/summary.json`，SHA-256 为 `89c01a7d275b82f636d0a500b78b522dc11d38557f7c7f1f3fc518eee28a2ed0`。

真实工作网格、系统动态主题、四语导航与 TalkBack 在两台各 4/4 通过。API 37 TalkBack 首次 instrumentation 完成后，系统异步解绑使立即读取的无障碍开启值仍为 1；外层读回恢复为原值 0，保留此次失败。在相同的包和脚本上完整重试，服务状态、真实焦点、点击和恢复全部通过。设备放行回执位于 `phase6-r3-controlled-queue`。R3 的同机性能使用与 R2 相同的历史 A、原规则和脚本，另存 `phase6-r3-formal-perf-emulator-5594` 与 `phase6-r3-formal-perf-emulator-5572`，不会沿用 R2 的性能结论。

#### R3 API 26 首批实测

在同一部 API 26 模拟器按 A/B/B/A 安装并切章 20 次，各轮 p95 为 49.02、48.67、52.89、48.55 ms，峰值 PSS 为 119,909、125,852、125,391、120,312 KiB。R3 p95 中位数 50.780 ms 高于原版上界 49.02 ms。R3 峰值 PSS 中位数 125,621.5 KiB 高于原版中位数 120,110.5 KiB，差值 5,511 KiB。两项无回退要求均未通过。第四轮 A 的日志曾出现 ADB 5037 短断，但该轮实际完成全部选择与取消操作、返回 0、轮后实装哈希和恢复回执均已核对。

R3 的 180 次混合阅读全部进入正确阅读器，错绘和返回位置偏差均为 0。第 3–5 轮暖组首页 PSS 极差 2,056 KiB，第 6–8 轮为 1,924 KiB，第一至第八轮共增加 8,858 KiB。R3 冷组清过缓存再回首页，驻留原生 View 从 R2 的 197 降到 106 个，Native Heap 的 PSS 减少 888 KiB。总 PSS 从 138,974 变为 139,548 KiB，p95 从 43.13 变为 48.50 ms。R3 正式比较使用新一轮原版样本。源、工作负载、失败与原始采样完整保存在 `phase6-r3-formal-perf-emulator-5594`。

#### R3 API 26 完整性能判定

历史 A 的首个混合尝试在第八遍暖组第 19 项（fixture 906，期望 RGB 187/116/119）未取得预期像素。已有八整组 160 次通过，以及最后一遍前 18 项通过；未生成末遍最终统计。该旧版尝试没有保存失败帧或 XML，显示内容未知。保留 `a-mixed/attempt-20261202T064542.435402Z-0880e5` 的错误和恢复记录。新尝试从冷组开始重跑 180 次，同一暖 PID 完成八遍，包含原失败项，回读 R3 哈希正确。最后采用完整新尝试 `a-mixed/attempt-20261202T071512.570581Z-eabc72` 及已验证的完整 B。

| API 26 同机指标 | 原版 A | R3 B | 预登记判定 |
|---|---:|---:|---|
| 切章 p95 中位，ms | 48.785 | 50.780 | 回退 |
| 切章峰值 PSS 中位，KiB | 120,110.5 | 125,621.5 | 回退 |
| 冷 / 暖组 p95，ms | 33.99 / 25.84 | 48.50 / 32.79 | 均回退 |
| 冷 / 暖组阅读峰值 PSS，KiB | 145,434 / 152,488.5 | 148,972 / 154,533.5 | 均回退 |
| 冷 / 暖组回首页 10 秒 PSS，KiB | 138,948 / 142,756.5 | 139,548 / 142,058 | 冷组回退；暖组通过 |

两包均完成冷 20 次、暖 8×20 次，错绘和锚点偏移均为 0。暖组第 3–5 遍首页 PSS 极差为原版 1,553 KiB、R3 2,056 KiB。API 26 的八项比较有七项未通过。详见 `phase6-r3-performance-verdict.json` 及两次历史对照尝试的 `restored.json`。

#### R3 API 37 及双端最终判定

API 37 同设备原版和 R3 均完成 180 次混合阅读，候选与原版均为零错绘和 0 px 返回偏移；暖组第 3–5 遍回首页 PSS 极差分别为 2,276 和 1,139 KiB。四次同机切章各完成 10 次选择与 10 次取消，A/B/B/A p95 为 35.85、36.37、36.14、35.95 ms，峰值 PSS 为 150,964、156,007、155,680、150,287 KiB。

| API 37 同机指标 | 原版 A | R3 B | 预登记判定 |
|---|---:|---:|---|
| 切章 p95 中位，ms | 35.900 | 36.255 | 回退 |
| 切章峰值 PSS 中位，KiB | 150,625.5 | 155,843.5 | 回退 |
| 冷 / 暖组 p95，ms | 35.73 / 35.13 | 37.67 / 36.855 | 冷组回退；暖组通过 |
| 冷 / 暖组阅读峰值 PSS，KiB | 193,602 / 196,546 | 201,722 / 205,929.5 | 均回退 |
| 冷 / 暖组回首页 10 秒 PSS，KiB | 184,079 / 186,846 | 191,515 / 195,461 | 均回退 |

R3 两台设备各有七项性能比较未通过。候选 R3 对比 R2 在 API 37 的冷组阅读峰值少 3,052 KiB，回首页 PSS 少 3,019 KiB，但与同轮原版仍有差距。两端正式采集、安装和最终恢复全部结束，`phase6-r3-performance-verdict.json` 的两端 pending 和 errors 为空，`phase6-r3-gate-status.json` 综合结果为 false。逐轮帧与 PSS、工作负载、恢复凭据分别位于 `phase6-r3-formal-perf-emulator-5594` 和 `phase6-r3-formal-perf-emulator-5572`。

试验源 `7acafa8c51d34b7861e7927cb589431a50570227` 从 R3 分出，仅调整选中标签在深层阅读页面下的生命周期，以及不传图标、标签或加载动画时的按钮构造。源清单位于 `phase6-r4-ui-trial/source.json`，本地私有引用为 `refs/pixeval-ui-validation/phase6-r4-ui-trial`，当前分支的 R3 产品与这两项试验分别留档。

#### API 26 阅读器驻留内存

同一台 API 26 模拟器依次启动原版 A 和 R3，使用相同的访客、本地书和交互。每版在八个节点采集应用进程的 `smaps` 和前后两次 `dumpsys meminfo`。首次进入阅读器、目录尚未打开时，R3 映射 PSS 多 6,045 KiB，同步后的系统统计多 6,043 KiB。映射中 `[anon:libc_malloc]` 多 3,955 KiB，APK 内 `lib/x86_64/libnsh.so` 的执行页多 1,768 KiB、只读页多 252 KiB。后二者全部为私有干净页。第 20 轮总差仍为 5,621 KiB。16 次采样中，后置系统统计与映射的差额在 −64 至 +2 KiB 之间。

映射表只能定位到分配器和整段文件映射，无法判断某个对象或函数承担多少驻留。该组诊断独立于前述正式性能门禁。两个 APK、UID、应用目录及恢复配置的核对结果与原始映射见 `phase6-r3-memory-attribution` 下的 `comparison-1088a454a0.json` 和 `mapping-allocator-elf-3cebf2d873ad.json`。

#### API 37 分阶段原生分配采样

另在 API 37 对原版 A 与 R3 的正常服务测试包做同机访客对照。首次冷启动采样出现客户端缓冲溢出，两版均只有首页稳定前的一个快照，原始失败保存在 `phase6-r3-memory-attribution/api37-live/attempt-7e18a33de965`。重测使用同机已验证的 16 MiB 客户端缓冲区、64 KiB 采样间隔、5 秒快照和 120 秒窗口。原版与 R3 均从真实的第 11 章进书；打开后核验目录容器和其内可点击章节，关闭后再次核对章节。

重测的两个目标进程各有 24 个周期快照。按阶段末的采样存活 malloc 字节数计算，R3 比原版在首页多 2,062,736 B、选书入口多 3,185,040 B、首次进书多 3,078,544 B、目录打开多 3,578,256 B。首次进书到目录打开的两版本差额增加 499,712 B。这些估计值与 PSS 分别计量。两版均有无法完整展开的原生调用栈，目前可以定位差额出现的阶段，尚无法据此选定一个应用函数或对象作为修复目标。重测、原始轨迹和恢复收据在 `phase6-r3-memory-attribution/api37-live-v2/attempt-681649ba42cf`。设备前后两包、UID 10247/10248、显示、SELinux 与双栈状态一致，两份状态文件的 SHA-256 均为 `0d2419ccf015bd1b5f7be4b00bd128755cbdcf92af96e353b35578a93dd9be88`。

两版选书入口按同一任务配对，原版从首页选书，R3 从下载中心选书。完整分阶段数值、调用栈覆盖率与复跑命令见 `phase6-r3-memory-attribution/API37-HEAP-RUN-V2-681649ba42cf.md`。采样诊断独立于正式门禁中的章节帧耗时与阅读峰值 PSS。

#### R4 局部试验

试验源已打包为两份 x86_64 APK。普通包（正常服务实现、访客隔离）SHA-256 为 `1cb20d184614aa267f99badaf4cc26c420b15b8788cec09d402c3b5224dfd462`，固定包（文件响应、合成账号）为 `821de594dbf068dd13a068cfbef0f204e85e069fff903390d16a4f10210b01a1`。归档清单为 `phase6-r4-ui-artifacts.json` 和 `phase6-r4-ui-SHA256SUMS.txt`。构建、静态检查、选中标签生命周期和按钮可选子节点的 Headless 专项已通过。正式分支仍使用上节 R3。

API 26 真实入口访客与固定账号专项均通过。访客首页、下载、更多分别滚动 49、49、51 px，跨标签返回时偏移均为 0 px。固定账号第六张真实封面与草稿隔离也通过。57 张截图、55 份无障碍树、设备设置与安装核对收据在 `phase6-trial-first-round/phase6-r4-ui/emulator-5594/attempt-20261202T092706.239703Z-95e97c6a`。

R4 在 API 26 的四个性能阶段均已完成。同轮原版 A 和试验版各独立完成 20 次冷组与 8×20 次暖组；成功轮次均为零错图、零锚点偏移。下表以原定八项标准判定。候选仅章节 p95 进入原版观测范围，混合阅读的六项全部回退，未采纳 R4。其代码及双包留在独立归档，API 37 没有运行 R4。

| API 26 同机指标 | 原版 A | 试验 R4 | 判定 |
| --- | ---: | ---: | --- |
| 章节 p95，ms | 55.475 | 55.195 | 通过 |
| 章节峰值 PSS，KiB | 121,986.5 | 126,715.5 | 回退 |
| 冷 / 暖组 p95，ms | 39.98 / 26.975 | 50.06 / 36.755 | 均回退 |
| 冷 / 暖组阅读峰值 PSS，KiB | 138,461 / 148,719.5 | 146,484 / 156,882.5 | 均回退 |
| 冷 / 暖组回首页 10 秒 PSS，KiB | 135,060 / 139,029.5 | 141,777 / 145,335.5 | 均回退 |

暖组第 3 至 5 遍返回首页的 PSS 极差分别为 714 / 1,425 KiB，均满足 4,096 KiB 的稳定性门槛。两次切章对照因 Windows ADB 客户端无法连接本机 5037 端口而作废，保留全部原日志。提交 `163e1017` 为已确认在发送命令前发生的回环超时增加识别，沿用原有两次重试上限。三份实际错误与七项边界用例完成红绿回放；宿主收据为 `phase6-adb-loopback-retry/host-replay.json`。原版与 R4 使用同一修正脚本完整重跑 A/B/B/A，四轮 p95 为 53.20 / 56.91 / 53.48 / 57.75 ms。判定只计入这次完整对照，两组混合阅读仍保留原脚本和收据。见 `phase6-r4-ui-performance-verdict.json` 与 `phase6-r4-ui-formal-perf-emulator-5594`。

试验结束后将 API 26 上的两包还原为 R3，已核对两个实装 SHA-256、UID 10112/10113、数据目录、显示与双栈隔离设置。最终收据为 `phase6-trial-first-round/phase6-r4-ui/emulator-5594/attempt-20261202T110016.317859Z-8f4116d8/journal.json`。该机上的试验事务已关闭。

#### 从归档复核 R3

以下命令从本机既有证据重新计算 R3 的性能及综合判定。归档目录 `phase6-r3-archived-harness` 保存当时实际读取的 131 份测试脚本、固定测试文件、配置与翻译。已逐一验证其矩阵摘要与八份正式性能阶段收据一致。两个评估器在性能超限时返回退出码 1，原因可分别在 `phase6-r3-performance-verdict.json` 和 `phase6-r3-gate-status.json` 查看。

```powershell
$proof = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/ui-33d1f6ce'
$py = Join-Path $env:LOCALAPPDATA 'PixevalNshValidation/evidence/m6-a0637ee5/tools-venv/Scripts/python.exe'
& $py -B -X utf8 "$proof/evaluate-ui-performance.py" --build phase6-r3
& $py -B -X utf8 "$proof/phase6-gate-report.py" $proof --build phase6-r3 --repo "$proof/phase6-r3-archived-harness"
```

### R3 续测：分离界面和原生库

从 `3276ace0` 开始的这轮调查保留上面的正式判定。第一组在 API 26 的同一实际入口组合原版 A 与 R3 的两套界面和两个原生库。每个 APK 按包内条目核对来源、签名与未压缩 ELF 的映射偏移。交叉包仅用于访客、系统选书和同一本 75 章 EPUB。四格均完成首页至目录的 15 次观测。首轮一次只读 SELinux 查询中断的记录在原目录，恢复后重新完整测量。

| API 26 短对照的原生堆，KiB | A 界面 / A 库 | A 界面 / R3 库 | R3 界面 / A 库 | R3 界面 / R3 库 |
| --- | ---: | ---: | ---: | ---: |
| 首页 | 9,140 | 9,074 | 11,508 | 11,769 |
| 首次进书 | 15,810 | 15,553 | 18,710 | 20,254 |
| 首次打开目录 | 17,850 | 18,537 | 20,466 | 22,206 |

保持原生库相同，切换至新版界面使首页原生堆增加 2,368 / 2,695 KiB。另用含相同两套源代码、仅启动路径不同的 R3 完整/简化界面对照。简化访客首页和下载中心并省去导航图标后，首页 View 数从 96 降至 35，原生堆从 11,602 降至 8,976 KiB；选书入口 View 数从 100 降至 43，原生堆从 13,001 降至 9,624 KiB。这些是区分开销来源的单遍观测。交叉包及摘要见 `phase6-cause-cross/index.json`，原始帧、内存、树和恢复凭据在 `phase6-api26-short-controls/emulator-5594`。保留原有功能的候选须另做双端正式验收。

在同一 APK、相同代码和显示条件下，API 26 又跑了九个独立冷进程。四种干预各有前后相邻的完整界面对照。首页只简化访客内容时少 51 个 View、原生堆减 2,287.5 KiB；只简化导航时少 10 个 View、减 659.5 KiB；只简化下载时首页 View 数不变、减 270.5 KiB。三组一起简化时首页减 2,805 KiB，下载入口减 3,526.5 KiB。下载入口只简化本页则少 47 个 View、减 180.5 KiB。选择器、安装摘要、18 次完整采样、相邻差和末次恢复核验分别见 `phase6-cause-shell/single-apk-shell-domains.json` 与 `phase6-api26-short-controls/domain-emulator-5594/attempt-20261202T121555-d384064f`。最后清理临时 EPUB 的返回码异常，复查文件已不存在、两包仍为原散列；原事务状态保留失败。

API 37 运行完整 R3、空图标源、原版、关闭图标淡入和第二次完整 R3。空图标源保留全部几何，首页五个导航图标的实测墨迹全部消失。R3 两次首页原生堆为 17,830 / 17,862 KiB，空源为 17,178 KiB；目录两侧 View 数同为 304，空源比 R3 少约 946 KiB 原生堆。关闭淡入的两枚阅读器图标与第二次 R3 逐 RGB 像素相等，26 个无障碍节点及坐标也相等。这次短帧观测未核实正式门槛。见 `phase6-api37-icon-controls/runs/attempt-20261202T115037-7f0726f3/icon-summary.json` 和 `phase6-cause-icons/ICON-EXPERIMENTS.md`。

20 次目录打开的主机对照中，单行改为原生可点文字能减少渲染节点，API 26 首开时确实少 32 个 View，短测没有显示帧耗改善。另一种做法在首次打开后保留目录列表、关闭时摘除原生 Overlay，20 次累计 Create 从 2,220 降至 112，10 次纯关闭累计 Delete 从 1,110 降至 0。记录在 `phase6-cause-retained-contents/trace-1/summary.json`。应用内二次打开、系统返回、读屏和不同书籍的双端效果需用同一候选验证。未访问页面裁剪和空图标源属于诊断包。

1000 项六类本地下载的主机对照将小说临时资源改为按需持有，单条 WorkItem 从 1,200 B 降至 552 B。同容量哈希表实测少分配 1,327,104 B，UniFFI 队列快照逐字节相同（487,177 B，SHA-256 `a40a2599dde3ceeed1fee5c114b88a89212ae6c680fd279f70d9b5c9ad233b61`）。另对 HTTP 客户端作延迟初始化：访客本地文件和固定传输无需创建 TLS 配置及连接池，首次正常请求仍使用独立配置的原传输。14 项主机测试通过，含环回 HTTP 与固定传输；设备性能另记。实验输入、复跑脚本和原始输出在 `phase6-cause-download-heap` 和 `phase6-cause-network`。

本地分支已接入按需持有小说资源（`7f36cb39c`）和移动端队列变更通知（`187ac3ba8`）。1000 条记录、20 次通知并回读时，消除了 20,000 条随后会被丢弃的行快照。原外部回调仍可接收完整快照。覆盖恢复、账户隔离、重入和小说导出的 39 项下载测试通过；真实 App 的搜索与删除将列表从 1000 条更新为 999 条。命令、输入和逐项输出见 `phase6-cause-download-heap/report.md`。

API 26 两本本地 EPUB 的对照中，保留目录的方案在关闭后仍有 234 个 Android View，同一路径 R3 只有 125 个。该方案已排除。另用同一份 ELF 单独改变重定位编码，保留全部 3404 个导出和 APK 内其他有效负载。压缩后，访客首页的该库 PSS 从 41,356 降到 37,936 KiB，书内从 42,316 降到 39,216 KiB。首页和书内进程总 PSS 分别降 476 / 1,819 KiB。两书共 20 个真实动作完成并恢复至 R3，见 `phase6-api26-short-controls/mapped-product-emulator-5594/mapping-comparison-20261202T131040.641144Z.json`。正式性能判定仍以同候选双端完整回归为准。

#### Android 运行时依赖和六类媒体对照

首个组合实现了可回收的原生目录、以同一组 SVG 生成的 Android 矢量图标、局部扁平化的访客界面和画廊可见项复用。API 37 模拟器的图标对照覆盖 8 对显示导航栏的场景，共 40 个图标区域；点击目标、坐标、选中态、标签、背景和主墨色一致。抗锯齿边缘有 13,728 个变化像素，最大单通道差为 40/255。原始截图与独立计算见 `phase6-api37-icon-controls/runs/attempt-20261202T132719-e462ab1f/vector-independent-nav-replay.json`。同端六类本地媒体独立对照中，总 PSS 各降 1,024–1,691 KiB，打开 CBZ 和 JPEG 的短测 P95 上升。

源 `7a598b0c` 的正常服务 APK 与 APS2 短测 APK 分别见 `phase6-cause-builds/phase6-cause-reader-android/status.json` 和 `phase6-cause-android-relocs/attempt-20261202T132221Z/status.json`。API 26 原版→组合→原版共 36 次访问，三臂均为零错图、最大锚差 0 px；冷六类 P95 依次为 62.50 / 138.96 / 125.60 ms，温六类为 31.92 / 78.82 / 83.24 ms。该组合没有通过冷帧短筛。

固定版本 NSH 虽然请求 `js,highlight,svg`，实际 Android Cargo 图还经 OAuth 依赖启用了编辑器、终端、图表等组件。锁定 OAuth 上游生产源、许可证和登录实现保持原字节，仅把其 Android 平台依赖改为让应用选择功能。源 `92b2dfbd` 的实际平台图为 `highlight,js,svg`；正常服务 ELF 从 102,240,536 B 减至 79,611,208 B，APS2 短测包的 ELF 为 77,227,320 B。四语帮助的 32 组正文、链接、文字样式、可选择状态和布局经新旧渲染器对照通过；将公式加入法语材料后，新测试按预期失败。宿主与来源证据分别在 `phase6-cause-help-math`、`phase6-cause-oauth-platform-features`。本地源码 `3c715a94f` 接入该组合与 Android APS2 构建配置，双端完整验收待同一候选配对。

#### 六类媒体的进入、返回与目录回收

API 26 把原有 `gfxinfo framestats` 回包按定位卡片、进入阅读器并核对像素、返回画廊三个动作留档。每组使用 1000 项本地资料访问 6 种格式，先冷启动，再在同一进程中保留缓存重做。四组共 76 份原始回包，独立复算逐帧身份、帧数和 P95 均一致。正常服务精简包 SHA-256 为 `a973eb882d39896ab8ad482bb6f29e82614f2ae0b5003e7cd752beca1ce9019c`。原版和精简包的 24 次访问均零错图、返回位置最大偏差 0 px。

| API 26 六项短测 | 原版冷 | 精简包冷 | 原版暖 | 精简包暖 |
| --- | ---: | ---: | ---: | ---: |
| 整组 P95，ms | 115.91 | 141.65 | 41.09 | 85.75 |
| 定位卡片 P95，ms | 82.80 | 87.78 | 25.51 | 66.70 |
| 进入阅读器 P95，ms | 183.08 | 450.64 | 70.89 | 170.55 |
| 返回画廊 P95，ms | 106.92 | 96.52 | 42.24 | 94.20 |
| 阅读峰值 PSS，KiB | 144,842 | 139,662 | 146,002 | 141,677 |
| 回首页 10 秒 PSS，KiB | 136,273 | 132,674 | 137,457 | 129,138 |

精简包的阅读峰值和回首页驻留在这次冷、暖短测中均下降。各组最大的帧耗时差都在进入阅读器时。主机 CPU 使用率中位数按表列顺序为 84.10%、89.53%、66.08%、87.51%；本次数据尚无法把整段差额归给应用的某项改动。分段、宿主负载和逐帧复算见 `phase6-api26-short-controls/partition92-emulator-5594` 内的 `frame-comparison-20261202T140932.326791Z.json`、`host-intervals-20261202T140932.358242Z.json` 和 `raw-recheck-20261202T140932.413290Z.json`。同包双端完整矩阵和正式性能判定仍待验。

前一个组合（正常服务，SHA-256 以 `9d16e516` 开头）在 API 37 的原版→组合→原版对照中，冷组 P95 为 42.67 / 54.79 / 44.69 ms，暖组为 37.43 / 64.85 / 54.46 ms。三臂全部 36 次显示正确、返回偏差 0 px。该组合的原生目录在 API 26 的 2× 字号下实际显示 10 个按钮，选至第 61 章、重开目录、系统返回和切到同名第二本书均通过。API 37 的 75 章 EPUB 首开创建 19 个可见行，4 次选择、2 次关闭均完成正文像素核验。两个专项分别见 `phase6-api26-short-controls/native-twins-emulator-5594/attempt-20261202T134600-f41dd9c1` 和 `phase6-api37-original-six/chapter-runs/attempt-20261202T140446-d5712d18`。

#### R6 候选源码与双端选型

API 37 也完成了精简运行时的原版→候选→原版六类媒体短测。冷组 P95 为 64.07 / 52.63 / 36.38 ms，暖组为 57.77 / 55.04 / 47.85 ms。暖组从阅读器返回画廊单项为 38.27 / 47.29 / 36.15 ms。冷组阅读峰值 PSS 为 181,232 / 175,689 / 180,340 KiB，暖组为 183,144 / 176,558 / 182,763 KiB；回首页 10 秒 PSS 分别为 170,613 / 162,956 / 168,771 和 171,197 / 163,366 / 171,304 KiB。36 次打开均验证了内容像素并回到原锚点。114 份原始回包与三臂分段复算在 `phase6-api37-original-six/window-runs/attempt-20261202T141011-84ccec94`。

R6 产品源为 `2df75983ed9c70928d6581c062ad72cd58ed90f3`。提交 `fb1db04b6` 让图库和书架一次读取完成项所需的几个字段，其余字段仍由队列自己的快照提供。三次宿主进程在同一组 1000 项真实文件上分别扫描插画、书架和混合列表，每次均少 5,000 次分配；包含磁盘 I/O 的三组墙钟时间区间互有重叠。新旧两个 Rust 实现均从真实 App 入口按原顺序打开、返回六类媒体，验证筛选、同文件去重和同名书。更多数据、逐阶段视图与复跑命令在 `phase6-cause-list-projection/COMPLETED-OUTPUT-PROJECTION.md`。

提交 `2df75983e` 由可见画布负责不透明黑色背景。Ugoira 移除一个同域不透明父背景，图片和漫画阅读器移除两个；只有选中的原生章节行需要圆角背景。主机获得的 8 个场景中，每个场景的 1,260,000 个受影响背景像素合成一致。独立 APK 曾只改入口字节码，原生库、映射位置和另外 97 项有效负载的压缩字节全部保留，便于在模拟器区分绘制与原生耗时。复跑与范围在 `phase6-cause-reader-overdraw/READER-OVERDRAW.md`、`phase6-cause-reader-bytecode/README.md`。

正常服务包与固定传输包共用上面的 R6 产品源。二者采用不同测试应用 ID，普通包用隔离的访客与本地作品，固定包使用文件响应及合成账号。原版性能比较继续使用 `33d1f6ce` 的独立归档 APK。正式包配对、主机测试、两端视觉矩阵与完整性能门槛由 `phase6-r6-*` 目录另行记录。

R6 正常服务包 `phase6-r6-candidate/Pixeval.apk` 为 77,893,767 B，SHA-256 为 `ea028ad59dadf64b8bf880b80a169b949bf5f10c635593febbba55e1f4769b37`。正式 NSH 构建的 ELF SHA-256 为 `6a6d4e61a0fd48051efb6e5f364d092333af00e42495761e0ae8834facec5692`，解开后核对了 374,327 B 的 APS2 重定位段。用这份 APK 从实际入口完成了以下两项专项。

- API 26 在 2.0× 系统字号先后打开两本同名、同目录且正文不同的 EPUB，第一本从第 1 章选到第 61 章，第二本从第 1 章选到第 4 章。重开目录、系统返回后的选中状态与正文像素均正确。四屏 36 个完整按钮高度均为 48 dp，32 个未选按钮的选中背景像素数均为 0。逐动作 PNG、XML 和恢复回执在 `phase6-r6-native-twins-api26/attempt-20261202T150915-fd698293`。
- API 37 打开四象限 CBZ，点击画布隐藏工具栏后再恢复。三次的原生画布边界均为 `[0,0,1344,2992]`。物理中心 448×448 和 96×96 区域的逐像素差异均为零，四种固定颜色均有覆盖。见 `phase6-r6-api37-canvas/runs/attempt-20261202T150938-2b69277a/sessions/01-TRIAL/canvas`。

固定包 `phase6-r6-offline/Pixeval UI Offline Fixture.apk` 为 77,996,167 B，SHA-256 为 `e4f9820cce9bc4e286a222bea835f0b29956f9d520cb7c58212117086ed40938`。其文件响应与合成账号只进入独立测试包。两个 APK 都从真实 `App.tsx` 构建，证书一致，包标识不同；归一化入口摘要均为 `cffb370964286b291554b421ccc2fd176e7f9b7d924ed8c1583093dbacec5ef6`。26 项 Node 测试全部通过，独立 TypeScript 与 NSH 检查退出码为 0。完整包、命令、冻结源码对照和校验单在 `phase6-r6-artifacts.json`、`phase6-r6-SHA256SUMS.txt` 和 `phase6-r6-build-preflight/paired-release.json`。此处记录的是制品及静态检查，正式设备结论依后续同版本收据判定。

#### R6 正式设备与主机实测

API 26 的正常服务访客和固定响应包各跑完 18 组尺寸、字号和主题组合，36 次场景均在首次执行通过，保留 298 张 PNG 与 226 份 XML。作品网格、跟随系统主题、四语导航及 TalkBack 四个脚本均通过。运行后核对了安装包哈希、显示与安全设置恢复。矩阵、逐任务原始结果与恢复回执索引在 `phase6-r6-controlled-queue/emulator-5594-released.json`，SHA-256 为 `4847ac75afde7696f42dc69a01afb80081d588c3af07c4a97ed3278d8735e5ca`。

主机首次全量 Cargo 在 34 套测试中得到 109 项通过、3 项失败，退出码 101。一次缩略图测试创建磁盘缓存时返回 Windows 错误 112；清出可用空间后需要重测。同轮两项 Headless 分别未能在图片分享错误后返回作品流刷新，以及在漫画第 20 页打开目录后定位“第 11 页”。完整输出保留在 `phase6-r6-full-native/cargo.log`。该轮失败均计入历史，下次运行结果另记。

API 37 同样完成两个包各 18 组配置及四项任务流。首轮 32/36 通过，四个固定数据场景因发现页横向选项栏未重新停在原锚点 1 px 内而失败。沿用同一驱动、同一阈值，用 `--resume` 逐一重跑这四格后全部通过。首轮的失败原图、手势记录和后续合格收据均已保留；独立的加长手势方案没有用于验收。API 37 的包、UID、系统设置、任务日志索引在 `phase6-r6-controlled-queue/emulator-5572-released.json`，SHA-256 为 `07f3ec235865f185569966fcc89b0f9535b6682f73b1cc4caea4bd690f24ae59`。

双端离线重放读取了 72 个通过场景的 629 张 PNG、485 份 XML，按原断言重建 144 对主屏几何，累计 15,762 个可见节点、2,102 个热区，其中 92 个在滚动后复核。最小热区 44 dp，两端最窄底栏边距 8 dp，三档字号的原生标签高分别为 16、24、32 px。固定数据的 144 个图片裁片、180 处图标和 72 组关系编辑器开合恢复均通过。逐场景收据见 `phase6-r6-visual-replay/attempt-20261202T163850.410971Z-e17624`，其 `summary.json` 的 SHA-256 为 `32e2022205708c9de29c934a509678ba45aad8e0d1229d270ee61ed197ff915e`。

主机第二次全量运行中，缩略图通过。图片、漫画及搜索三项失败。实际 Headless 原生树显示，画布或按钮可以先于覆盖它的弹层离场而可见。一次在漫画第 20 页发送 Back 前，控件的原生 Modal 733 仍存在，而旧的标识已经不存在；Back 移除了弹层，读者仍在第 20 页。图片错误分享另需确认原生错误对话框的内容、作答关闭，再等分享面板真正离场。搜索测试将来宾资料及菜单首次就绪与切换桌面菜单环境分开，等待实际筛选面板关闭后继续执行原操作。测试提交为 `eb5fb4c71`、`70af82689`、`40f985d7f`。定向 Cargo 在同一产品上通过 artwork 1/1、reader 2/2、search 1/1。命令、日志、观察器和复现输入在 `phase6-r6-joined-headless-20261202T163409.665481Z-41f35a`、`phase6-r6-search-headless-20261202T163620.079493Z-5a3a61`、`phase6-r6-reader-back-replay/diagnosis-70af82689.json`、`phase6-r6-artwork-back-replay/ARTWORK-SHARE-BACK.md`。

第三次正式全量 Cargo 在冻结的测试修订上跑完 34 套、112 项，全部通过，退出码 0。前两次失败保留在各自的目录，最新命令、完整日志和逐套计数在 `phase6-r6-full-native-attempt3`。此外，逐项核对下载队列投影及保留目录的独立库测试也通过。该门槛的运行目录为 `phase6-r6-build-preflight/download-unit-20261202T164201Z`。主机及双包释放收据为 `phase6-r6-controlled-queue/auxiliary-released.json`，SHA-256 为 `ff787e4bee722eff776cd86f1b11d0eba5ddf661cbfd52887104b99929adad20`。

#### R6 正式性能

API 26 四个采样阶段均执行成功，原版与候选各 20 次冷组及 8×20 次暖组访问均显示正确，滚动锚点最大误差 0 px。章节 A/B/B/A 的帧 P95 依次为 64.67、81.74、91.66、64.85 ms。R6 目录打开阶段快于原版，两次选章均较慢。四次采样的主机 CPU 中位数为 55.25%、55.15%、55.70%、56.80%。

| API 26 同机结果 | 原版 | R6 | 原判定 |
| --- | ---: | ---: | --- |
| 章节帧 P95 中位数，ms | 64.76 | 86.70 | 未通过 |
| 章节峰值 PSS 中位数，KiB | 126,562 | 117,343.5 | 通过 |
| 混合冷组帧 P95，ms | 43.37 | 57.77 | 未通过 |
| 混合暖组帧 P95 中位数，ms | 35.705 | 43.02 | 通过 |
| 阅读器峰值 PSS，冷 / 暖中位数，KiB | 144,763 / 150,691 | 140,462 / 143,636.5 | 两项通过 |
| 回首页 10 秒 PSS，冷 / 暖中位数，KiB | 136,286 / 140,193 | 132,361 / 134,932.5 | 两项通过 |

暖组原版的最高单轮值为 45.06 ms，第 4 轮原版 / R6 为 42.03 / 41.88 ms，符合原比较规则。R6 第 3 至 5 轮返回首页 PSS 极差 2,340 KiB。原始收据在 `phase6-r6-formal-perf-emulator-5594`，冻结评估器的 API 26 单端结果为 `phase6-r6-api26-formal-interim-20261202T175258Z.json`。API 37 正式采样及双端总判定另记。

API 37 的原版 / R6 / R6 / 原版各完成 20 次目录操作。章节 P95 依次为 53.65、52.98、67.81、51.73 ms，原版中位 52.69 ms，R6 中位 60.395 ms，超过原门槛。章节峰值 PSS 中位从 135,808.5 降到 120,701.5 KiB，此项通过。四臂主机 CPU 中位分别为 56.9%、55.8%、57.6%、57.5%。正式原件为 `phase6-r6-formal-perf-emulator-5572/chapters-abba/attempt-20261202T183657.003183Z-e20737/comparison/comparison.json`。

按原脚本的动作窗统计，API 26 两个原版臂选章有 53 个超 16.67 ms 的帧，R6 有 153 个。API 37 相应为 40 和 124 个，错过系统截止时间的帧从 39 个增加到 79 个。两端 R6 的打开目录 P95 都改善。上述取样窗还包含按下后目录消失、WebView 呈现正文和排队的绘制。输入到首个正确正文像素的延迟需要另行实测。

API 37 的 R6 混合冷组与 8 个暖组共 180 次访问，正确绘制 180 次，返回锚点最大误差 0 px。冷组 P95 为 48.78 ms，阅读峰值为 160,938 KiB，首页 10 秒为 148,349 KiB。暖组第 3 至 5 遍首页 PSS 极差为 1,309 KiB。运行记录在 `phase6-r6-formal-perf-emulator-5572/b-mixed/attempt-20261202T175605.445740Z-e93348`。原版混合组也完成 180 次访问，全部正确，返回锚点最大误差 0 px。

| API 37 同机结果 | 原版 | R6 | 原判定 |
| --- | ---: | ---: | --- |
| 章节帧 P95 中位数，ms | 52.69 | 60.395 | 未通过 |
| 章节峰值 PSS 中位数，KiB | 135,808.5 | 120,701.5 | 通过 |
| 混合冷组帧 P95，ms | 46.07 | 48.78 | 未通过 |
| 混合暖组帧 P95 中位数，ms | 45.355 | 46.335 | 通过 |
| 阅读器峰值 PSS，冷 / 暖中位数，KiB | 166,703 / 169,040 | 160,938 / 164,556.5 | 两项通过 |
| 回首页 10 秒 PSS，冷 / 暖中位数，KiB | 157,341 / 159,043 | 148,349 / 151,091 | 两项通过 |

两端都完成四个原定性能阶段并还原 R6 普通包。原判定器共比较 16 项，12 项通过、4 项超界，缺失项为 0。冷组回首页 10 秒时，R6 在 API 26 和 37 分别多 33 和 35 个 View，两端都只有 1 个 Activity、1 个 ViewRootImpl、0 个 WebView。代码映射分别少 10,200 和 10,004 KiB，原生堆分别多 4,172 和 116 KiB，整进程 PSS 分别少 3,925 和 8,992 KiB。按作品与访问序号配对的阅读器 PSS 共 360 对，R6 每对都更低。逐访问结果与动作分段在 `phase6-frame-attribution/phase6-r6-formal-breakdown-20261202T193433.620397Z-eaf7f8`。

`phase6-r6-performance-verdict.json`（SHA-256 `ec7010894a05cf3013688e2232fa47f1467318227e1439ee8ac699ba497913b9`）保存两端逐轮原值与判定。`phase6-r6-gate-status.json`（`60bb3da7310da64fdebc3d1413e8feecd18e134b46f01383d9e911c2ca6b05cb`）记录总门槛未通过。正式性能结束后的视觉重放退出 0，收据为 `phase6-r6-visual-replay/attempt-20261202T193354.928388Z-1ff491/summary.json`。固定包只使用合成账号和文件服务。普通包的访客与本地阅读路径在阻断出站网络的情况下验证，真实在线账号和服务仍未验证。

目前的短对照从同一 R6 普通包区分打开、纯关闭、同章重选、相邻章切换及输入方式，另用同一 WebP 对照点按、阅读控件和正确像素。原始数据分别写入 `phase6-r6-chapter-cause`、`phase6-r6-chapter-input`、`phase6-r6-webp-boundaries`。实测收益决定后继产品源。

#### API 26 选章与冷开图片短对照

R6 正常包在同一个 75 章 EPUB 完成 10 个动作并恢复设备。直接点选相邻章两次各产生 7 帧，P95 为 118.95 / 70.56 ms。先等目录完全静止再点选，仍各有 7 帧，P95 为 89.16 / 89.73 ms。直接系统返回的四次结果为 1–2 帧，15.12–28.28 ms。先从目录切到导出面板、移除原生列表，再返回正文的两次结果都是 1 帧，分别为 19.99 / 19.03 ms。原始帧、画面、正文变化和恢复记录见 `phase6-r6-chapter-cause/attempt-20261202T193434.930270Z`。

同一 WebP 971 的原版 / R6 / 原版冷开对照均验色成功，滚动锚点误差为 0 px。按下到首个正确像素的观测区间依次为 372–863 / 392–890 / 380–897 ms，三个区间重叠。R6 在静止画面隐藏和显示工具栏各测两次，每次只产生 1 帧，4 个同长无输入窗口均为 0 帧。原始证据在 `phase6-r6-webp-boundaries/attempt-20261202T193722.493408Z`。独立处理 R6 冷开中间帧时，按画布边界测得的 37 px 位移配准，模式、分享和更多图标的白色像素均与最终帧逐点一致。当时正文的 72 个区域均为最终亮度的约 34.9%。对应原图和像素重算收据为 `phase6-r6-page-presentation/registered-actual-r6-20261202T194850.023597Z.json`。

本地诊断源 `dc4f5209f` 仅对 Android 已解码的整页正文图关闭默认渐显。普通 APK 为 `phase6-cause-r6-whole-first-frame-candidate/Pixeval.apk`，SHA-256 `2b28b19063f34c49ca5cc57beaf751e2a16fc9df713930d616e9e8bfd148d9f6`，来源及构建命令见 `phase6-r6-product-trials/phase6-cause-r6-whole-first-frame/build.json`。另一项单变量实验用静态按压和键盘焦点反馈替换目录系统 selector，已分别复现原版 DEX、核对替换 DEX 与原签名，APK 及收据在 `phase6-r6-chapter-input/dex-20261202T195240.451202Z`。对应实验结果如下。

原 R6 正常包的 12 个平衡窗口直接比较普通点按、对同一行发送系统无障碍 ACTION_CLICK 和无输入。选回当前章时，普通点按两次产生 6 / 5 帧，无障碍点击 1 / 1 帧。选相邻章分别为 7 / 7 和 3 / 3 帧。4 个无输入或只刷新节点的对照均为 0 帧。应用选择当前章会直接返回，因此这部分额外绘制可以独立于正文换页重现。测试恢复了工作网格原 Activity、649 号任务和 84 个无障碍节点。首次尝试在要求前台为系统桌面的检查处退出，未安装助手或更改资料，该次记录保留。实际通过的输入实验为 `phase6-r6-chapter-input/attempt-20261202T200439.178437Z-f8eb8f`。

R6 / 整页直显实验包 / R6 三臂，在同一进程、相同阅读画布和工具栏内首次从 WebP 971 切换至 JPEG 970。应用帧统计依次有 17 / 3 / 19 个新帧，P95 为 60.516 / 26.121 / 47.982 ms。两个 R6 对照均捕捉到 15 个正文区域同时部分透明的帧，三个工具图标的白色像素均原位且足色。直显包在全黑等待后显示完整颜色。点击至首个正确像素的区间分别为 471–814 / 193–516 / 240–737 ms，区间重叠，无法给出确定的节省毫秒数。三臂都成功回到原位置并恢复设备。复跑命令与原始窗口见 `phase6-r6-page-presentation/README.md` 和 `phase6-r6-page-presentation/attempt-20261202T200747.022100Z`。后续冷 20 次混合阅读短筛使用原始 1000 项资料及六种格式检验整组效果。

#### API 26 目录按压反馈对照

在同一份 75 章 EPUB 上，各包各跑两轮原脚本。每轮含 10 次选章和 10 次系统返回，前后两轮使用 R6，中间两轮仅将列表的系统涟漪改为静态按压和键盘焦点指示。四轮都显示了预期正文并恢复了游客资料。

| 顺序 | 整轮 P95，ms | 选章 P95，ms | 选章长帧 / 总帧 | 选章渲染队列 P95，ms |
| --- | ---: | ---: | ---: | ---: |
| R6 第一次 | 78.95 | 90.11 | 78 / 79 | 38.48 |
| 静态指示第一次 | 73.02 | 76.79 | 74 / 74 | 26.46 |
| 静态指示第二次 | 64.13 | 61.78 | 47 / 47 | 18.50 |
| R6 第二次 | 85.32 | 88.98 | 107 / 108 | 32.63 |

两次静态指示的选章耗时均低于前后 R6，两轮之间的选章帧数仍相差 27。数据来自 `phase6-r6-chapter-input/trial-20261202T201417.872012Z/selector-comparison.json`。另一单变量 `777e3bedf` 保留系统列表外观，让可点击行在抬起时直接走原选择回调。它已独立构建成普通服务诊断包，SHA-256 `09b868f9a90b5f8433a8d758ecfab35bfea785cc7c88ea6d3c4611ceab5678f0`。原类和原 DEX 均已逐字节复现，来源、签名和每个 APK 成员的核对记录在 `phase6-r6-chapter-input/dex-20261202T202412.721571Z/receipt.json`。本段数据均不计入新候选的正式门槛。

静态指示的行为验证在同一端分别切换浅色、深色主题。两个主题都能取消按压、拖动列表、用方向键选择并显示正确正文，也均通过真实 TalkBack 的聚焦、激活和返回。焦点框两处采样的水平边缘均有 80% 达到 3:1。按住时的像素反馈未全部捕获，浅色三次只有第二章抬起前的采样达到预定面积，深色三次均未达到。结果记为 `measured-feedback-unmet`，原始截图和输入时钟在 `phase6-r6-chapter-input/selector-feedback/attempt-20261202T202413.116240Z`。结束后复核两个 R6 APK、游客资料、系统设置及工作网格原任务的 84 个节点，归还收据在 `phase6-r6-chapter-input/controller-return-attempt-20261202T202413.116240Z.json`。

可点击行也实际完成了四轮原章节操作。按 R6 / 可点击行 / 可点击行 / R6 顺序，选章帧数为 102 / 71 / 65 / 82，选章 P95 为 108.06 / 92.05 / 128.71 / 118.60 ms，整轮 P95 为 100.35 / 85.87 / 105.90 / 109.46 ms。它减少了选章帧数，尾部耗时的改善未能稳定复现，暂未采纳。该变体的专项按压和读屏验证工具已准备，设备上仍未运行。原始数据和归还收据在 `phase6-r6-chapter-input/trial-20261202T204126.566094Z`。

#### API 26 整页直显的冷组 20 次访问

三轮都从普通服务 APK 的真实首页进入，在 1000 项独立本地资料中按原脚本顺序访问六种媒体。每轮 20 次验色和返回均成功，锚点最大误差为 0 px。两轮原版是冻结的改版前 APK `2c8bc69e…`，中间是整页直显实验包 `2b28b190…`。

| APK 与顺序 | 整组 P95，ms | 超过 16.67 ms 的帧 / 总帧 | 阅读器峰值 PSS，KiB | 返回首页 10 秒 PSS，KiB |
| --- | ---: | ---: | ---: | ---: |
| 原版第一次 | 49.23 | 889 / 3,194 | 140,831 | 133,903 |
| 整页直显 | 54.71 | 1,067 / 3,114 | 133,874 | 130,070 |
| 原版第二次 | 50.06 | 941 / 3,202 | 141,463 | 133,379 |

直显包的冷组 P95 比两次原版高 5.48 / 4.65 ms。按第一轮原版实际 P95 49.23 ms 逐帧比较，直显包在长 PNG 的进入及切适宽窗口比两轮原版多 20 / 21 帧，在 CBZ 的进入及选择第 1 页窗口多 25 / 15 帧。按第二轮原版 50.06 ms 重算，两组差额分别为 19 / 21 和 24 / 14。每轮保留 61 个应用帧快照、60 个动作窗口、20 张正确媒体截图和 20 个阅读器内存样本。原始结果、逐帧 CSV、按相同作品配对的重算与设备归还收据在 `phase6-cold20-screen/attempt-20261202T202830.409692Z-989409`。这些窗口包含多个用户动作，仍需分别观测模式面板关闭、条带呈现与漫画首页。

#### API 26 长图与漫画的分步采样

整页直显包从真实作品流打开长 PNG、打开模式面板、选择适宽三个分段共测到 15、29、36 帧，其中超过第一轮原版冷组 P95（49.23 ms）的分别为 3、2、10 帧。单独打开面板再按系统返回，返回只产生 3 帧，均低于 49.23 ms。适宽切换的一张中间截图中，897 个正文区域相对稳定帧的中位亮度为 77.27%，同期六个悬浮图标的白色像素位置和亮度均与稳定帧一致。用系统返回取消面板的中间截图中，正文和工具栏图标同时变暗。前者和分条正文自己的渐显相符。连续两次真实滑动后，原生树可见两条宽 720 px、高 5,760 px 的正文图像。

同包打开漫画网格产生 29 帧，其中 10 帧超过 49.23 ms；点第一页产生 13 帧，其中 5 帧超过该值。进入正文时，原先显示 16 张缩略图的网格退到后台，其原生高度从 1,184 增到 1,280 px，并新建了 2 个缩略图节点。更早的作品流也新建了 1 个图像节点。这次实测确定了后台重排，尚未确定新增节点的解码时间或造成了多少慢帧。所有分段实测、额外的两次连续操作、原图、无障碍树、原生树、逐帧回包及设备归还收据在 `phase6-reader-entry-steps/attempt-20261202T205101.826723Z-3fb51a`。其中 `pixel-evidence/replay.py` 可从保存的输入重新计算亮度与六个图标掩膜。

据此准备了分条直显对照。诊断源 `d9014623e` 相比整页直显包仅改变 Android 已解码分条正文的渐显时间。另一路同书换章对照 `cb4545117` 的普通包 SHA-256 为 `5d92f3fa71cd9dd7dda25c787c844bdfafa4dff1622372ac005b1763f38b011b`，仅原生库与 R6 不同。两者的设备效果在此断点尚待实测。原始构建和版本绑定保存在 `phase6-r6-product-trials`。截至这个断点，最新正式验收仍为 R6，双端四项性能回退仍然有效。

#### 同一本书换章与漫画网格的进一步对照

在 API 26 的 Chrome WebView 69.0.3497.100 上，普通服务包从首页经系统文件选择器打开同一份 75 章 EPUB。重复原脚本的 20 轮操作，每臂含 10 次选章和 10 次系统返回。实验包仅对同书已就绪、正文较短且满足复用条件的章节更新现有文档；复杂内容沿用完整导航。

| 按实际顺序 | 总帧数 | 整轮 P95，ms | 选章 P95，ms | 选章超过 100 ms 的帧 |
| --- | ---: | ---: | ---: | ---: |
| R6 | 158 | 121.18 | 128.33 | 7 |
| 同书换章第一次 | 158 | 82.18 | 91.06 | 3 |
| 同书换章第二次 | 183 | 89.32 | 102.87 | 7 |
| R6 | 157 | 102.63 | 113.87 | 5 |

两次配对均降低了整轮和选章 P95。两组的选章帧数中位数由 78.5 增到 93，章节峰值 PSS 中位数由 111,288 增到 111,847 KiB。两侧原包、访客数据、前台工作网格和系统状态均已归还。原始 164 份帧回包、正文像素、四臂报告与独立复核在 `phase6-r6-chapter-render-scroll/android-frames-20261202T210311.988520Z` 和 `frame-replay-20261202T211308.193397Z`。这里的比较对象是 R6；同书换章方案与冻结改版前原包的正式双端比较尚待执行。

同一次 API 26 漫画网格截图中，屏内六张已解码缩略图的 3,608 个内容点先显示占位底色，下一帧分别达到最终颜色的 89.91% 至 90.27%，再达到最终颜色。同期六处文字与按钮按像素相同，六个背景采样也均相同。独立重算为 `phase6-r6-gallery-draw/pixels.py` 和 `s-grid-photos.json`。分条直显普通诊断包的 SHA-256 为 `ec15844cbffe31a692bd49a8418b6aaac380abe4cc412a0c9a4dcf635ec0983c`。源码 `48115586e` 的独立画廊底距对照普通包 SHA-256 为 `aec5e5060faffc942feb7ebe39f3b8aedb769e69a0bd874d6a9b1a9b12ff47e2`。两项分别验证原生库和入口字节码的改变，实际设备收益仍待对照。

同书换章的独立行为核对已完成。两包均用真实单指滚动首章后选第二章，四份正文像素与直接翻至第二章一致。实验包通过非零段落锚点、主题切换、旋转、进程重启和内置 Noto 字体核对。系统字体与 Noto 的平均像素差为 19.37/255，Noto 冷重开差为 0。在两本同名 75 章 EPUB 中，2× 字号分别定位到第 61 和第 4 章，高亮和系统返回均正确。归还时再次识别原工作网格任务及 84 个节点，原始收据为 `phase6-r6-chapter-render-scroll/android-behavior-20261202T211243.502882Z/run.json`。

工作分支分别以 `d2ce71834`、`3b99d3884` 接入已实测的整页直显与同书换章。五个产品文件的 Git blob 与其各自实测实验包的源码逐一相同。这是待整合验证的产品断点。正常服务和固定服务同一最终版本的正式结果仍待生成。

#### 两端长图像素与 API 26 条带直显对照

API 37 的普通服务整页直显包也捕获了与面板遮罩相互独立的正文变化。作品 951 的连续操作中，中间截图的 897 个正文区域均约为最终亮度的 32.5%，六个原位置工具栏图标仍为纯白且掩膜完全相同，下一截图正文达到最终颜色。两本漫画各有 10 张可见缩略图，最早能配准的网格截图中它们均已稳定；本次没有捕获 API 37 的缩略图渐显过程。四次返回锚点偏差均为 0 px。该端这次只作像素和行为观察。两包及私有资料、权限、网络、原桌面和后台通知任务的归还记录见 `phase6-reader-entry-steps/api37-real-S-20261202T211347504Z`。

API 26 的两侧使用整页直显包 S，中间使用只多了分条直显的 T。三次从已打开的模式面板点适宽，P95 为 92.643 / 64.807 / 84.460 ms，录得 30 / 24 / 37 帧，超过 49.23 ms 的帧数分别为 7 / 4 / 14。后侧 S 再次出现六个图标完全稳定而正文仅为 62.89% 亮度的中间状态。T 与前侧 S 都直接采到最终色。三臂均核对了两条图带、两次触屏滚动、正确图像和返回锚点。

未拆步的另一张长图从点作品到首张正确适宽正文的观察区间为 3.952–4.526 / 3.784–4.175 / 4.215–4.735 秒。前侧 S 的起始作品行露出 59 px，另两臂分别为 502 / 496 px，末次适宽控件位置相同。三组各自返回原锚点。前两组区间有交叠，不能由截图推出精确提前量。两侧单步帧数据均支持将 T 接入工作分支，本地提交 `28d34e922`。完整像素、输入、帧与归还记录在 `phase6-reader-entry-steps/attempt-20261202T212142.221055Z-55e87b`；`png-outcomes.json` 的 SHA-256 为 `bb5192ab988b736eb2618ba5e01f572b27ffbc6c27a847e8dbc07776b2567a83`。

#### 漫画网格缩略图直显的 API 26 对照

三轮均从作品流点开本地漫画 986，再选第一页，另用 956 连续点按，验证正确正文与返回锚点。前后两轮为已含整页与分条直显的 T，中间用只多了已解码漫画缩略图直显的 Z，普通 APK SHA-256 为 `94130598ef123a403706f7adb7b07f982f9a6a414d5b052b69781be771b80ecb`。

| 真实动作 | 前侧 T | Z | 后侧 T |
| --- | ---: | ---: | ---: |
| 打开网格帧数 | 30 | 22 | 25 |
| 打开网格超过 50.06 ms 的帧 | 12 | 5 | 7 |
| 打开网格 P95，ms | 231.203 | 231.667 | 296.168 |
| 进入第一页帧数 | 14 | 12 | 13 |
| 进入第一页超过 50.06 ms 的帧 | 9 | 6 | 9 |

六张图均达到最终像素的观察区间分别为 861–1197 / 473–894 / 718–1205 ms，连续路径从点作品到正确第一页为 2350–2792 / 1962–2450 / 2152–2672 ms。两组区间分别有重叠。六张完整缩略图、圆角、标题、页号以及操作控件在三轮稳定截图中逐像素相同；唯一变化的 1,312 个像素位于 8×164 px 的系统滚动条。六次返回均为 0 px 偏差。两类动作在两侧比较中均减少了长帧数。该改动已接入本地提交 `e327926c8`。它覆盖漫画网格、瀑布流和漫画页码选择器，保留本地作品流文件缩略图的现有显示逻辑。原始三臂、独立像素复算和环境归还位于 `phase6-reader-entry-steps/gallery-cbz/attempt-20261202T212857.360928Z-52bc00`。

#### 漫画前进后退时被覆盖的画廊

在 API 26 的 S/G/S 三轮中，点开漫画 986 的第一页后，两次 S 后台画廊的可滚动区均从 936 增至 1,032 px，缩略图数从 16 增至 18，更早的隐藏作品流从 4 张增至 5 张。只改变画廊底部留白的 G 保持原 936 px、16 张缩略图和 4 张作品流图片，前台各自新建 1 张正确正文。三臂六处缩略图、焦点、两次返回和原锚点均通过，采样中没有白帧。基于后台布局的实测结果，工作分支接入 `2ead867a6` 以保持画廊视口。

三臂点第一页的 P95 为 145.40 / 128.06 / 108.39 ms，高于 49.23 ms 的帧分别为 6 / 4 / 6。合并打开画廊和点第一页两个窗口，超出该数的帧数是 14 / 16 / 13。G 无独立整段提速结论。三臂数据、两处实际原生视口、逐对象比较及归还收据见 `phase6-reader-entry-steps/gallery-cbz/attempt-20261202T213552.005520Z-693399/sgs-comparison.json` 和同目录的 `handoff.json`。

#### 已选改动的普通服务组合

源码 `0cf7934fd6f20e686735790e3369a11fa9c2e70f` 组合了整页与分条直显、漫画缩略图直显、被覆盖画廊的视口保留及同书换章。七个产品文件逐一与工作分支 `2ead867a6` 的 Git blob 相同。使用 App.tsx 按普通服务的真实 Android x86_64 入口重新构建，237 个来源文件均与冻结源码匹配。产物 `phase6-cause-r6-reader-chapter-combined-candidate/Pixeval.apk` 为 77,930,631 字节，SHA-256 `50cf9ecef720ae3e72ff2fcd109a0bc581b13fab95d606f21e5e9155805f3bb2`。与 R6 相比仅入口字节码和原生库发生变化。真实签名、入口、文件映射及源树收据在 `phase6-r6-product-trials/phase6-cause-r6-reader-chapter-combined/combined-identity.json`。

工作分支同一组产品输入通过了锁定 Cargo 的 artwork、novel、reader 定向回归，共 6/6，退出 0，日志位于 `phase6-followup-host/accepted-reader-first`。API 37 实际分条直显包的 981 及 951 的最终 897 个区域和六个工具栏图标均与整页直显对照相同。951 的整页直显包出现独立半亮正文，分条直显包的取样中没有出现该中间状态。该端只作像素与正确性观察，原始证据为 `phase6-reader-entry-steps/api37-real-T-20261202T214716636Z/same-position-s-t.md`。这份组合普通包用于先和改版前原包作同机对照，正式固定数据包、正常服务包以及两端全量验收结果另行记录。

独立的章节列表触摸对照在浅、深色均使按住区域及时显色。六格中有四格同时满足文字对比与反馈要求，当前选中章在两种主题上只有 4.023:1 / 4.031:1，低于 4.5:1。该变体没有并入上面组合。实测图和原包归还见 `phase6-r6-chapter-input/early-preview/attempt-20261202T214314.847321Z`。只改变选中行按住时文字不透明度的后续诊断已单独打包，最终门槛仍使用原标准。

#### 组合普通包与改版前原包的目录实测

在 API 26 上，从实际入口选取同一本 75 章 EPUB。按原版、组合、组合、原版顺序，每臂完成 10 次选章、10 次系统返回和 20 次正文像素断言。组合包为上节的 `50cf9ece…`。

| API 26 | 原版 A1 | 组合 M1 | 组合 M2 | 原版 A2 |
| --- | ---: | ---: | ---: | ---: |
| 整轮 P95（ms） | 69.73 | 95.11 | 86.52 | 69.42 |
| 打开目录 P95（ms） | 69.65 | 54.03 | 48.31 | 70.04 |
| 选章 P95（ms） | 76.25 | 102.78 | 94.93 | 50.32 |
| 系统返回 P95（ms） | 24.63 | 73.79 | 82.70 | 22.38 |
| 总帧数 | 386 | 184 | 172 | 383 |
| 峰值 PSS（KiB） | 120287 | 111378 | 111013 | 118124 |

原版与组合的整轮 P95 中位数分别为 69.575 和 90.815 ms。峰值 PSS 中位数分别为 119205.5 和 111195.5 KiB。两次组合打开目录均较快，选章和返回的帧耗仍超标。取消不更换正文。独立重算的两个组合臂在取消时共有 57 个超过 50 ms 的帧，两个原版臂共有 0 个。取消时组合的 render_queue P95 为 28.58 / 34.05 ms，原版为 0.14 / 0.58 ms，四臂布局均低于 1 ms。该阶段计时尚不能指认具体绘制对象。

逐操作、安装及设备归还收据在 `phase6-chapter-original-screen/attempt-20261202T215406.022047Z/run.json`。164 份原始 gfxinfo 的独立重算、每帧 CSV 和哈希在 `phase6-chapter-original-screen/api26-replay-20261202T220340.973109Z`。本轮只完成了组合普通包的章节对照。


两个原版臂的 20 次取消均只绘制 1 帧。组合的 57 个慢帧集中在 8 个取消窗口；20 个选章窗口则每次都有慢帧。原始分窗也可能包含打开菜单后迟到的帧。

在同端 R6 原包的四个无输入窗口中，目录打开先绘 2 帧，随后在首帧约 1,614–1,624 ms 时又开始绘制，13–15 帧持续 250–266 ms。两组等到完全静止的系统返回各只绘制 1 帧。相同目录、字号和页码的两张早晚截图，在列表右侧 56 px 内只有 8×141 px 的滚动条指示发生变化。应用所用 API 26 Material 主题的滚动条初始参数为 400 ms，设备实际 framework 的首次显示将其乘四，渐隐为 250 ms。组合 M 的取消长帧也落在同一时间段，部分窗口随后才发生返回。四次相邻章点选在等待与不等待的情况下均有 7 帧，仍需另外核对点选路径。原图、逐帧时间、设备资源与系统方法哈希见 `phase6-r6-chapter-input/idle-audit/audit.json`，SHA-256 为 `c092d1373d90ee461b5b455ae3ce56c9a984f0393780a0ee37783d937d40f652`。

#### 组合普通包的混合冷组

API 26 继续以原版 / 组合 / 原版顺序完成三臂，每臂从 1,000 个本地成品中实际访问 20 项。60 次访问的像素均正确，返回锚点误差均为 0 px。三臂 P95 为 58.34 / 51.98 / 48.14 ms，帧数为 3195 / 3006 / 3168。组合比前一个原版快 6.36 ms，比后一个原版慢 3.84 ms。三臂的宿主 CPU 中位分别为 64.7% / 62.6% / 59.7%。组合阅读峰值为 134303 KiB，两个原版为 144435 / 142565 KiB，三个首页内存时间点也均低于两侧原版。

逐帧重算分别使用两个实际原版 P95。以 48.14 ms 计，进入 CBZ 的超出帧数为 44 / 25 / 45，长 PNG 为 6 / 9 / 4，EPUB 为 83 / 92 / 87，动图为 7 / 16 / 9。以 58.34 ms 计，相应为 40 / 20 / 33、2 / 2 / 0、54 / 76 / 69、4 / 15 / 6。作品 936 的 EPUB 和 931 的动图在两种切点均有剩余差额。APK、恢复回执、原始帧、独立汇总和逐窗统计在 `phase6-cold20-screen/attempt-20261202T220317.558651Z-f39b71`。本组没有取代原正式性能判定。

#### API 26 目录滚动条与按压反馈

同一 R6 正常服务包在两次无输入打开中各绘制 16 帧。仅改变章节列表滚动条渐隐后，两次各绘制 2 帧。在打开后的 2.8 秒内，两次都消除了原来各 14 帧的延迟绘制。四次独立的系统返回各绘制 1 帧。原包早期目录与试验包在 0.696 秒和 2.808 秒时的目录逐像素相同。试验包的 141 px 指示条在真实滑动后下移 95 px，可见章从 1–11 变为 8–18，返回后正文与原始图一致。

首个原包观察器把底层 WebView 的标题也计入章节范围，从而在滑动断言退出。该次操作已恢复原包和前台。限定原生列表的可点行后，原始 XML 证明原包确已从第 1 章滑至第 8 章；该动作后未执行的返回另记。只补跑了试验包，逐帧、图像、两份归还记录及原包数据绑定见 `phase6-r6-chapter-scrollbar/android-20261202T222136.322962Z/run.json`。

另一个独立普通包在真实按压时保留选中章文字墨色。六个按住、取消或抬起的窗口均达到原有可见面积及正文 4.5:1 要求，浅色文字分别为 7.202 / 5.043 / 9.622，深色为 5.415 / 10.284 / 6.562。取消、拖动、键盘及原工作网格归还均经复核。六格原图在 `phase6-r6-chapter-input/selected-ink/attempt-20261202T221551.946499Z`。

源码 `ff8197cfa6879f8f9d381ced6a9935101afe372b` 将上面两个章节变化加入先前的阅读器组合。正常构建入口为 App.tsx，普通包 `phase6-cause-r6-reader-steady-scroll-ink-candidate/Pixeval.apk` 的 SHA-256 为 `7227c40383a0b606ef5fca48044cb09d892cfddd232398719dbc33f24aba2f31`。相对上个组合普通包，仅 `classes2.dex` 的有效载荷有变化。此前的原生库和入口字节码均逐字节相同。签名、来源及比较依据在 `phase6-r6-product-trials/phase6-cause-r6-reader-steady-scroll-ink/combined-identity.json`。该包目前用于与改版前原版比较。

目录滚动条与反馈的产品提交为 `adf4b3abf`，产品文件与上述普通包所用源码一致。API 26 对该普通包按原版 / 候选 / 候选 / 原版各执行 20 轮，四臂帧数为 376 / 91 / 91 / 380，整轮 P95 为 72.42 / 66.88 / 80.83 / 72.48 ms。候选中位数 73.855 ms 比两次原版的较高值 72.48 ms 高 1.375 ms，章节帧门槛仍未通过。峰值 PSS 中位数少 7579.5 KiB。候选 20 次取消每次只有 1 帧，均不超过 50 ms。20 次选章共有 27 帧超过 50 ms，其中 25 帧是其窗口的第 3 或第 4 帧。来源在 `phase6-chapter-original-screen/attempt-20261202T222653.860195Z`。164 份 gfxinfo 的独立复算在 `phase6-chapter-original-screen/api26-replay-20261202T223617.269332Z`。

针对剩余的选章输入，单独构建了由行接收普通点击的正常服务诊断包。它沿用列表的既有选章入口，在父级分发触摸时观察早期按压。源码为 `95f9f5911436d4aaa399d01b24f5416fc024d6a7`，普通包 `phase6-cause-r6-reader-steady-scroll-ink-row-click-candidate/Pixeval.apk` 的 SHA-256 为 `0aa892f305b69538eb7697ff90e2535034be084b519d4dde7543b374661c0bba`。与前包比较只有 `classes2.dex` 发生变化。原点按、取消、拖动、键盘、读屏、单次事件和双端性能须单独取证。

在 API 26 实测行点击归属的普通包，按原版 / 诊断包 / 诊断包 / 原版各执行 20 轮。四臂的整轮 P95 为 72.62 / 78.46 / 108.49 / 75.76 ms。诊断包的中位数 93.475 ms 高于两次原版中的较高值 17.715 ms。两个诊断臂的峰值 PSS 中位数低 7797 KiB。每个诊断臂仍有 40 个打开帧、41 个选章帧和 10 个系统返回帧，与前一个普通包一致。选章窗口第二帧相对首帧的中位时间从约 66.7 ms 降到 16.7 ms，耗时超限的第三、第四帧仍在。工作分支保留 `adf4b3abf` 的输入处理；未对该诊断包标记手势、读屏或正式双端通过。四臂及归还收据见 `phase6-chapter-original-screen/attempt-20261202T224618.854975Z`，164 份原始帧的独立复算见 `phase6-chapter-original-screen/api26-replay-20261202T225617.445248Z`。

在 API 37 的专项中，初版观察器拿静态主题色与系统动态色比较，首张目录截图的断言失败。按设备系统资源独立得到选中行底色 `#d9e2ff` 与墨色 `#021943` 后，原图上 17 个完整的 48 dp 章节行全部通过。进程在随后的系统选书器阶段中断。该次双书第 61 / 4 章、滚动条及读屏未完成。恢复后逐项核验两个 R6 APK、UID、普通 1391 份和固定 55 份私有文件、字号、网络规则及桌面任务。桌面的 32 个节点中，Pixeval 入口的辅助说明由“Predicted app: Pixeval”变为“Pixeval”，其余节点相同。原始失败、恢复范围、截图复算和桌面差异见 `phase6-final-reader-api37/attempt-20261202T223640.746223Z/RECOVERY.md`。

#### 实际触摸至正确正文的三条路径

API 26 使用工作分支已保留的普通包 `7227c403…`。从同一本 75 章 EPUB 的第一章顶部出发，每条路径实测两次，全程在同一设备和应用进程中对齐真实手指抬起时间、屏幕采集区间和帧记录。

| 每次的输入 | 帧数 | 抬起至首次采到正确正文的大致区间 |
| --- | --- | --- |
| 工具栏下一章 | 3 / 3 | 114–196 / 176–263 ms |
| 目录重选当前章 | 3 / 3 | 132–201 / 135–201 ms |
| 目录选择下一章 | 5 / 5 | 265–334 / 250–335 ms |

两次目录选择下一章均先采到仍与原第一章逐像素一致的正文区域，随后才获得整张与第二章参考图一致的画面。中间记录只覆盖 [20,217,700,768) 的正文区域；可以区分新旧章，不能给两条额外帧指定具体函数或认定中间整张画面仍为旧章。实际仪器六窗全部完成，R6 装回后一次只读 ADB 查询退出 255，原总收据保留 failed。随后独立核对普通及固定包文件、网络、系统状态及原工作网格，恢复判定为 true。见 `phase6-chapter-turn-input-route/attempt-20261202T225640.594230Z/OBSERVATIONS.md` 和同目录 `run.json`。

另制普通包，仅在同书、旧章与新章均处于章首且未发生正文交互时保留已存在的正文滚动容器。源码 `e779eafbdd2532a0c37ca76d9de377ade1962ece`，普通包 `phase6-cause-r6-reader-steady-scroll-ink-body-candidate/Pixeval.apk`，SHA-256 为 `30617de5a2ff0e847ad37169a4ecbf520b9a8f94514770db0b1c70765c43c195`。相对父包只有原生库变化。真实桌面 Chromium 完成 16 项功能检查和 9 对截图，截图逐像素相同，74 次无交互换章保留同一滚动容器。经过触摸、滚轮或键盘输入后仍更换容器并恢复目标锚点。首次浏览器观察器被正文 CSP 拒绝使用 eval，改为外部只读轮询后通过，产品 CSP 保留。见 `phase6-reader-body-reuse/RESULT.md`。

#### API 26 正文容器与目录列表的独立对照

在同一本 75 章 EPUB 上，每臂从正常服务包的实际入口执行 20 轮目录操作。下表的两端各自重新安装原版。每组都独立从 164 份原始 gfxinfo 重算，测试结束后还原设备环境。

| 变更 | 原版 A1 | 候选 1 | 候选 2 | 原版 A2 | 候选中位与同组原版上沿之差 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 已在章首时复用正文容器 L | 74.37 | 75.19 | 88.26 | 68.91 | +7.355 ms |
| 在 Android 使用既有 NSH 虚拟目录 F | 69.33 | 74.02 | 73.00 | 72.17 | +1.34 ms |

两项的章节整轮 P95 均未达标。章节峰值 PSS 中位数分别比各自原版低 6,979.5 和 5,348 KiB。虚拟目录普通服务 APK 对应私有源 `b311f04c9109cc9ddb4d7fdfbe692b313a8d610d`，SHA-256 为 `f4be92555882b0a115ca2db9494f073e848d88fac4675fbaf36cb60b1cc4bf15`。两个虚拟目录臂各绘制 407 帧，按打开、点选、关闭分别为 362/35/10 和 367/30/10 帧。

以各次打开的首个 intended-vsync 为零，在 72.17 ms 界线上，前 200 ms 的超界帧四臂分别为 0/13/7/1，350–800 ms 内为 8/9/13/16。80 个打开窗口的最后一帧均在 792 ms 内完成。虚拟目录相对原版增加的慢帧主要出现在打开之初。gfxinfo 没有记录对应的视图或滚动位置，不能由时间戳识别绘制对象。

L 和 F 的逐帧重算分别见 `phase6-chapter-original-screen/api26-replay-20261202T231139.238177Z/report.json` 和 `api26-replay-20261202T232416.388538Z/report.json`。F 报告 SHA-256 为 `6b0a2b7f403e135a1715cc99657842b82b0b22d38b90f40a8028cfbceb7a5fcb`。80 个打开窗口的时序与双原版界线见 `phase6-chapter-original-screen/f26/open-vsync-and-cutoffs.json`。这些是单端定位试验，正式双端裁定仍为 R6。

#### API 37 大字号选章与 API 26 本地成品入口

修订 `adf4b3abf` 的八个产品文件与 K 普通包的冻结源码逐字节相同，见 `phase6-after-r6-template/accepted-source-adf4b3abf.json`。在 API 37 的 2.0 倍字号下，通过实际入口打开两本同名的 75 章 EPUB，分别选第 61、4 章，重开目录核对选中行，系统返回后正文正确。滚动条定向检查的六个断言全部通过，含早期和稳定后的拇指、真实滑动后的位移，以及返回前后正文像素相同。

同次 TalkBack 试验绑定了系统服务，使用 shell 注入一次触摸时直接打开了第二章，未取得预期的两个独立焦点及双击证据。该项标为未验证。双包、两套私有资料、网络、辅助功能设置、权限与原任务树均已恢复。总收据 `phase6-final-reader-api37/attempt-20261202T233816.990319Z/run.json` 的 SHA-256 为 `a58a8df75e8bd9a749523f8d6d849535b6e119de86f6614a24a7516f2a90e424`。本次没有采集门槛帧耗时。

两个隔离的普通服务对照均从 App.tsx 打包，以同一份 M 访问本地成品。O 把“正在打开作品”移至已有计数栏，只有入口 bytecode 改变；P 在找到目标成品后结束文件扫描，只有原生库改变。

| 普通服务对照 | 源修订 | APK SHA-256 |
| --- | --- | --- |
| 打开提示 O | `d2a28b69d` | `4d2490f9d638f3606476d83176ac1ce5362c240aa6b6cb72e47b7557bc5b6a48` |
| 选中成品查找 P | `148519ef5` | `bdd1dcd73630853098e1c34211dba4319e7629c797ffefddc5eff04e6bd0f1b0` |

O 首次对照因带空格的动图时间文件路径被多加引号而中止。第二次核实了真实文件、EPUB 936 的正文与 0 px 返回误差，以及动图 931 正确帧；持续变化的内容未满足 UIAutomator 的空闲等待，播放控件尚未验证。两次均在第一臂退出并归还设备。原数据分别保存在 `phase6-reader-entry-steps/gallery-cbz/attempt-20261202T232823.382053Z-fae1a1` 和 `attempt-20261202T233145.788862Z-122b58`。P 与 M 的 98 个非签名成员、同证书和 16 KiB 对齐检查见 `phase6-cold-source-audit/m-selected-stock-verification.json`。五臂媒体对照的入口为 `phase6-cold-opening-status/five-screen.py`。两个试验包尚无正式双端裁定。

#### API 26 开目录跟踪与五个完成的实测臂

普通包 K 经工具栏下一章、目录重选当前章、目录选择下一章各两次。候选主线程的 layout 调用分别为 0/0、1/1、1/1，WebView 的 OnDrawHardware 调用分别为 2/2、0/0、2/2。两次目录异章均顺序获得菜单、旧正文和正确目标章的像素。gfx、view、webview、input、sched 跟踪恢复成功，两个虚拟 CPU 的 overrun 均为零。跟踪调用和屏幕采集各有自己的时间区间，不能给一次具体调用指定最终上屏的像素。六窗汇总见 `phase6-chapter-turn-input-route/attempt-trace-20261202T234500.046755Z/system-trace/route-summary.json`，SHA-256 为 `02163027d9494f373194df26a001a8abe2f18c68ee984d218621a93fc0d54061`。该次时长只用于定位。

通过普通 App 的本地作品流，在 M/O/M/P/M 五个臂中分别实开 986、956、936、931。20 次媒体像素正确，20 次返回锚点均为 0 px。三个相邻的 M/O/M 臂在同一设备事务内完成。选中成品查找的 M/P/M 三臂跨越设备归还，间隔 106.763 和 104.222 秒。原因分别为 P 的隔离夹具建目录、最后 M 的观察器临时路径只读检查返回 ADB 255，两次均发生在相应臂的作品操作前。保留了三份顶层收据及全部独立归还记录。

| 入口实测 | 第一臂 M | 仅改打开提示 O | 中间臂 M | 仅改查找 P | 最后臂 M |
| --- | ---: | ---: | ---: | ---: | ---: |
| CBZ 986 打开时列表位移 | 33 px | 0 px | 33 px | 33 px | 33 px |
| EPUB 936 打开时列表位移 | 33 px | 0 px | 33 px | 33 px | 未采到中间态 |
| EPUB 936 超过 58.34 ms 的帧 | 32 | 18 | 22 | 23 | 19 |
| 动图 931 超过 58.34 ms 的帧 | 4 | 6 | 4 | 3 | 3 |

动图 931 没有可用于位移配准的中间画面。O 对 EPUB 的该窗 P95 为 551.642 ms，两侧 M 分别为 473.272 和 495.683 ms。P 的动图窗口 P95 为 207.358 ms，两侧 M 为 247.283 和 223.747 ms；P 的 EPUB 窗口为 509.462 ms，超过两侧 M。录屏与控件观测开销单列，这些定向窗口没有证明整组冷 P95 获益。分支以 `56575a956` 保留 O 对作品网格的几何修复，P 仍为私有对照。

逐窗报告位于 `phase6-reader-entry-steps/gallery-cbz/attempt-20261203T000742.896953Z-0d1419/five-summary.json`，SHA-256 为 `5ef491aebc016e5296ddb72749e5f2b36b46a8b80a62daef974dd590a558ce6d`。同目录的像素配准 `five-opening-shifts.json` SHA-256 为 `796a73fb4c079065e532e20c8ab8a7e976ed18fc8c1a6d406ea83fbd05a9fd6d`。复跑命令及逐事务路径见 `phase6-cold-opening-status/RESULT.md`。

#### API 37 原版对照与冻结读屏脚本

在 5572 的 x86_64 API 37 模拟器上以普通服务包依次实开原版 A、K、K、原版 A，每臂 20 轮。四臂章节 P95 分别为 54.32、57.65、54.88、53.74 ms。K 中位 56.265 ms，比同轮原版上沿高 1.945 ms，两组配对均慢，章节帧耗门槛未通过。四臂峰值 PSS 分别为 128006、113651、114006、128469 KiB，K 中位少 14409 KiB。原始 164 份 gfxinfo、80 份 meminfo、84 张正文 PNG 和 10 份归还收据均已复核。K 的 14 个超过 54.32 ms 的帧中，12 个落在选章窗口。复算报告 `phase6-chapter-original-screen/k37/api37-attempt-20261203T001247.429427Z/report.json` 的 SHA-256 为 `fbddc6ccb860bed0b96f3e55181d4c5c514bab46588d83f4823adbe89ace6b46`。

同一 K 普通包另行通过计划原有的 `talkback.py emulator-5572 --reader`。390×844、160 dpi、2 倍字号下绑定系统 TalkBack，在实际阅读器聚焦并激活前后翻页、目录与第 2 章，返回第 1 章后再打开目录并执行系统返回。Instrumentation 返回码为 -1，双包、私有文件、辅助功能、通知授权、显示与前台均恢复。原收据 `phase6-final-reader-api37/attempt-20261203T003044.794268Z/run.json` SHA-256 为 `4debde5f59722b1326ba2f2cead8234dcc3ec53c3abe8fca709966756aef4a4b`。前述 shell 点击未取得的物理探索与双击证据仍单列；本次没有采集语音输出。

#### API 26 四语打开提示与下一轮目录对照

O 普通服务包在 360×800、160 dpi 的 API 26 模拟器上，从访客入口实开本地生成的 CBZ。中、英、法、俄各测 1.0× 和 2.0×，八组均通过。32 个居中画面核对了实际排版，另有 163 个正在整页平移的画面，按同一控件的窗口位移和墨迹配准复核。刷新按钮高 44dp、宽 72–173dp。2.0× 法语和俄语提示均能完整换为两行。真实缺失文件的报错、恢复文件后的刷新及阅读均通过。O 与 R7 的作品流组件和这些本地化字符串相同。

英语两组来自已归还的中断批次，仅计入该批次已完成的两组。后续观察器中断时，恢复程序核对了原私有目录、安装包、网络规则和前台，余下四组另行实测。逐组证据、输入与复跑方法见 `phase6-cold-opening-status/layout-probe/README.md`。八组汇总 `all-cells-with-prefix.json` 的 SHA-256 为 `ff9edb64f4be17ab92e90799e58454c274c4f91bf986eeeb45fd17f69b6e9c38`。

目录异章切换的独立普通服务诊断包使用 `f206911a03fe1420f9e6913a7b59b5b1463a1b25`。它在符合条件的小型本地文本章上，等待对应 WebView 的目标章节绘制回调后再收起目录。签名 APK 的 SHA-256 为 `5f20e6a7529be0023c3c1778d3f8c8bfedc3454f5f4f04062fc53716eb22f872`。实际 NSH 注册表、95 个 TypeScript 项目文件及打包后的六个桥接方法已核对。首次构建中断、重试和验签记录保存在 `phase6-chapter-visual-commit/stage2/STOCK.md`。本项只验证构建，设备上从松手至目标正文的耗时及异常回退待实测。

#### R7 普通服务包的 API 37 冷混合组

在 5572 上按原版、R7、原版顺序，每臂从独立访客环境启动 App 并清理一次图片缓存，再从 1,000 件本地成品连续访问指定的 20 件。60 次内容像素正确，60 次返回锚点误差均为 0 px。183 份原始 gfxinfo 已复核，网络、私有数据、两个安装包和前台均已恢复。

| API 37 实测 | 原版 A1 | R7 | 原版 A2 |
| --- | ---: | ---: | ---: |
| 绘制帧数 | 3,113 | 2,969 | 3,127 |
| 冷组 P95（ms） | 50.07 | 53.29 | 47.02 |
| 阅读器峰值 PSS（KiB） | 192,828 | 189,137 | 193,339 |
| 返回首页 10 秒 PSS（KiB） | 183,505 | 176,840 | 183,774 |

按既有逐次比较，R7 冷组 P95 分别慢 3.22 和 6.27 ms，两项 PSS 都低于两侧原版。在 50.07 ms 界线上，查找作品卡片窗口的超界帧数依次为 67、122、62。单看 981 号作品，三臂时间跨度为 1752、1756、1738 ms，超界帧数为 4、17、1。该组没有保存每一次滑动指令或过程中每一帧的卡片树，尚不能据此给具体控件归因。双侧比较和逐件证据见 `phase6-r7-cold37/attempt-20261203T005349.299122Z-a86fc3-replay.json`，SHA-256 为 `862470b2fb15852baf4e300e69299928ffe69a2bbea10c58abc6a8f6ce6b476a`。本组是 R7 的独立冷组对照；R6 仍是最近完整执行全部门槛的候选。

#### API 26 目录与正确正文的实际时序

同一目录入口和同一本本地 EPUB 顺序实装 K、等待目标绘制的诊断包、K。三臂均归还。实际松手时钟、屏幕取样和另一组独立的 800 ms gfx 窗口，共覆盖 36 个操作窗口，留存 144 张 PNG 和 72 份 gfxinfo。两次异章选择，前后 K 均采到两次旧正文，诊断包两次都从目录直接采到目标正文。第一次从松手到采到目标正文的区间分别为 245–307、370–437、242–324 ms，诊断包比前后两次 K 都晚。第二次区间分别为 247–312、325–392、357–426 ms。固定 gfx 窗口两次选择的帧数分别为 5+5、5+5、4+5。

诊断包证实能消除采样到的旧章，却未改善用户等到目标正文的时延，产品分支未采用该实现。该包额外的字体、返回、错误恢复、TalkBack 与正式双端性能未执行。复跑入口见 `phase6-chapter-visual-commit/stage2/RESULT.md`。三臂报告 `device/k-stage2-k-20261203T011101.844929Z/comparison.json` 的 SHA-256 为 `f42963546e15ed91e3b990e5547f7f5d719d42b3637325702476a282288c7200`，逐次 WebView 回调归因 `route-attribution.json` 为 `d60c5f6eeb5aed0f8ddf37a206d6dae724663108bba6c6d8a7994a40d8ac1453`。K 是前一轮正常服务对照；计划的发布门槛始终沿用改版前的 A。

#### 本地作品流与章首校正的定向检查

API 26 上，固定本地作品流外层导航高度的试验 H 与 R7 均通过 CBZ 首页双返回、键盘显示和关闭；两臂实际控件的十组边界与状态相同。打开 EPUB、转横屏再转回竖屏后，R7 的 936 号作品卡顶部回到 1059 px，H 从 1026 px 变为 637 px。两臂进入时已有 33 px 的位置差，本组未证实外层高度单独导致位移。实际 389 px 回退未通过，H 未采用。完整两臂及归还记录位于 `phase6-cold-media-trace/attempt-20261203T012854.634826Z-88f291`。

普通服务对照 G 仅将已异步解码的本地图片卡缩略图立即显示，页面选择器维持原有行为。初次打包混入了前一诊断的六个 javac 文件，D8 生成八个多余类。该包单独保存在 `phase6-r7-gallery-thumbnail/first-attempt-javac`。同一源码重新生成了与 R7 完全相同的 Android AAR，并确认相对 R7 只有 JS 字节码和 x86_64 原生库两项预期载荷差异。干净包 SHA-256 为 `dd4d9fc2fc2cbb8e9f9572a4d95ef048f4e4fb76119c9f33b255e5eff1a61d75`。实际 NSH 声明、TypeScript 和签名见 `phase6-r7-gallery-thumbnail/real-registry.json`。

另一个普通服务对照只在增量换章已经到达页首时省去一次重复滚动校正。真实 Chromium 158 的九组前后截图逐像素相同，滚轮、保存位置与窗口旋转后的恢复均通过。页首换章的动画帧请求由 2 次降到 1 次，反向回到页首由 5 次降到 3 次。Android 诊断 APK 的 SHA-256 为 `e149a1f200248a0176bae7505e9a40000d0cc02f40c71bdcb3b57fc9971daa0e`，相对 R7 只有原生库改变。复跑与浏览器证据在 `phase6-chapter-settled-top/RESULT.md`。两种诊断改动均待模拟器定向比较，尚未计入正式门槛。

#### API 37 图库与 API 26 章节短对照

API 37 以 R7、干净 G、R7 顺序选取既有冷组的前五件作品。首组帧耗时 P95 为 62.92、55.71、59.27 ms。986 号窗口分别为 69.60、54.00、56.67 ms，981 号为 52.56、56.74、47.74 ms。第二组单独采集运动画面。尽管三臂使用相同滑动命令，首个起点同为 2877 px 的两臂最终分别滑动 2765、2509 px。新出现的 JPEG 在三臂被采到正确颜色的时间区间重叠。两组共 30 次打开均显示正确内容，返回偏移最大 0 px，共保存 96 份 gfx、18 棵原生树和 16 份归还记录。G 对不同作品的收益方向不一致，尚未采纳。复算文件位于 `phase6-r7-gallery-locate37/attempt-20261203T015208.035186Z-8a1fc6/combined-result.json`，SHA-256 为 `a2c927ef83dda1099bf9334633fcdf69c8fdec24f1d56edf1a0f62d04e978a30`。

API 26 以 R7、省略已到章首的额外滚动校正、R7 依次打开同一 EPUB。每臂用两组独立实测分别采像素和帧。目录选下一章的 P95 为 81.89、118.01、82.70 ms，三臂均在两次松手后采到旧正文。工具栏翻章的 P95 为 53.73、62.97、50.28 ms。实际用户入口未显示收益，该试验到此结束。三臂均已恢复，144 张 PNG、72 份 gfx 及复跑命令见 `phase6-chapter-settled-top/RESULT.md`。逐操作比较的 SHA-256 为 `3a1779ff51939bde64dfa95d84c9597fb5c4df8a38b1787494873dd1e76ce872`。

#### Android 重复构建的类文件隔离

产品提交 `3ad45e4` 为每轮 javac 创建独立输出目录。在原来的共享目录放入实际退役的六个类后，原版再次产出含 25 个类的污染 AAR。修复版连续两次都产出 19 个类，与 R7 正常 AAR 逐字节相同，SHA-256 为 `01a1556a325a122fddd37130d4b2888ad5cd1b1d8fd55fe51b9cd84987d257a6`。第二次运行保留了已有 AAR 的修改时间。旧目录的六个文件仍在，每轮临时目录与待发布文件均已回收。运行与复算见 `phase6-r7-javac-fresh/proof-20261203T021225.852971Z/run.json`，SHA-256 为 `43e0c11fb8c2a7ea67b76e2e10c2d9376e71442085c97db04e0d7451a6b35211`。这项检查覆盖打包一致性，正式性能记录仍为 R6。

#### 旋转后保存原卡片位置

API 26 的正常服务包从首页进入本地作品流。以 R7、修复包、R7 三臂分别将 936 号卡片调到相同的 [360,1026,720,1184] 边界，打开同一 EPUB，执行竖屏、横屏、竖屏与系统返回。三臂的卡片顶沿分别回到 637、1026、637 px。旧实现把横屏恢复滚动位置时的回调当成一次新滚动，选中了另一列卡片。产品提交 `e6a193987` 保留原卡片与卡内比例，同时允许实际拖动和阅读器跳转覆盖它。实测横屏拖动后回竖屏得到新的位置；从图片 940 切换到 939 再退出时，两种屏向的 939 顶沿均为 256 px。两次设备事务均已归还。原生边缘重算报告的 SHA-256 分别为 `1790decdaa6f3de674a37ec1dd16002f3d4e7f27428f8dbe18cdd41342605690`、`ab8da1d52bd12ca66fa29451ed0f8c6a12921dfa28043399e957455d7b6d1aba`，原件与命令索引见 `phase6-gallery-restore-anchor/RESULT.md`。

同一提交在已有的千页漫画 Headless 用例中增加了旋转回原尺寸的卡片位置断言。两次均从实际 App 入口选择 CBZ 并滚动 12000 dp。旧实现的第 86 页从 −27 移到 −282.72266 dp，退出 101；修复后同一断言及原有网格切换断言均通过，退出 0。记录位于 `phase6-gallery-restore-anchor/headless-old-20261203T022118.165303Z`、`headless-fixed-20261203T022351.762897Z`。正式性能门槛及最终双端组合验收仍待完成。

API 37 原版/R7/原版既有冷组在查找卡片时共记录 1695、1665、1704 帧。其中 RenderThread 排队段的 P95 为 12.62、17.20、12.44 ms，提交绘制指令段为 5.82、8.39、5.47 ms。两段超过两侧原版较高 P95 的帧数分别为 84/161/83、84/157/77。布局段的 P95 为 0.91、0.97、0.93 ms，交换缓冲之后的 P95 为 26.08、25.97、26.53 ms。这些时间戳用于定位差异，无法据此测出某个方法的 CPU 或 GPU 时间。复跑 `phase6-r7-gallery-locate37/archived-stage-comparison.py`，输出 SHA-256 为 `bd591a25b741a7df262d477acc240026e02bd5c83d8e6a0368ad45ea6aba7499`。

#### API 37 的媒体类型图标对照

从正常应用内的图片阅读器返回作品流，使三臂从相同卡片、相同坐标开始。R7、仅隐藏媒体类型图标的诊断包 D、R7 的三个原生起点均为 2727、5352、8379 px。三臂对应的可见卡片边界及每次 34 点、898 px 的触摸轨迹相同，原生树中的装饰图标数为 6、0、6。三件作品各自的帧耗时 P95 如下。

| 作品 | R7 首次 | D | R7 末次 |
| --- | ---: | ---: | ---: |
| 986 CBZ | 35.276 ms | 37.298 ms | 41.878 ms |
| 981 长 PNG | 22.443 ms | 38.179 ms | 38.121 ms |
| 976 JPEG | 49.908 ms | 121.181 ms | 65.819 ms |

各臂最终滚动位置相差最多 42 px，976 的 D 臂部分触摸事件比计划晚 86 ms。本组没有观察到去掉图标的稳定收益，未采纳 D。九次打开均验证了正确的阅读内容，返回偏移均为 0 px。两个早先退出的尝试和三臂完成后的八份恢复记录均已保留。结果与复跑入口见 `phase6-r7-gallery-locate37/fixed-drag/RESULT.md`；`attempt-20261203T023420.912558Z-6d5980/fixed-drag-result.json` 的 SHA-256 为 `0adbe4fcb1b06a4a1d87c0556b88889162d4ac28381a3af18cbc1242f6c2f09a`。

## R7 的自然滚动与目录选择分段对照

API 37 上，原版和正常服务 R7 均从实际应用依次读取 996、991、986、981 四个本地媒体。8 次内容核对全部正确，返回偏移均为 0 px。对定位 981 的一次 898 px、145 ms 自然滑动，50 / 51 个原始帧全部匹配到各自的 FrameTimeline。两边九个共有卡片的内容坐标一致，实际起点相差 2094 px，共同经过的范围只有 607 px。

| 981 定位窗口 | 原版 | R7 |
| --- | ---: | ---: |
| 帧耗时 P95，ms | 138.44 | 132.19 |
| 绘制记录 P95，ms | 6.672 | 12.249 |
| 渲染排队 / 提交 P95，ms | 36.151 / 16.224 | 30.000 / 16.164 |
| 超过 50.07 ms 的帧数 | 13 / 50 | 22 / 51 |
| 每帧矩形 / 文字图集 / 圆角矩形执行批次的中位数 | 5 / 2 / 0 | 11 / 4 / 2 |

两边最长排队均伴随 RenderThread 已可运行但未获得 CPU 的区间。本次可定位到新界面每帧多执行的 Skia 批次；它们尚不能精确归到某个控件。正式冷组仍以 20 件同版对照裁定。原始滚动、实际几何、SQL 和逐帧结果在 `phase6-r7-gallery-locate37/fixed-trace/natural/attempt-20261203T025807.953163Z-be2163`。其中 `paired-natural-trace.json` 的 SHA-256 为 `70d887b30da0223eee63f6a1ff0863ec2393a3a06adc70b1a4a13308c1152b08`，`skia-per-frame.json` 为 `57f756603eff3daf2be5c313e457d07e2a52474f214dc0adb5dc6883f59bcd5b`。

API 26 上，原版 / R7 / 原版各从真实目录轻触当前章、下一章，并用阅读工具栏翻页，每项各两次。选择当前章的可见帧数依次为 1、1 / 4、3 / 1、1，三臂在这一动作都没有重绘网页正文；选择下一章依次为 2、2 / 6、5 / 2、2。下一章两次的 RenderThread 实际运行分别为 59、39 / 186、145 / 72、52 ms，三臂每次都只记录到一次小于 0.06 ms 的 layout。首次正文像素和运行队列的时间来自独立取样，不能据此识别触发额外合成的某一段代码。

末组原版的两次准备失败均已保留。再次进入时第二章语义就绪后五次截图仍显示第一章。准备脚本改为连续两帧匹配已归档的正文才开始测量，编译后 33 个方法中仅参考图准备方法改变。此次补测与原有 12 窗合计 18 窗，各次设备、私有目录及前台均已归还。运行 `phase6-chapter-a-r7-trace-stable/recovery.py prove` 可重验参考图。完整原始归档索引及三臂摘要见同目录 `RESULT.md` 和 `completed-stages.json`，后者 SHA-256 为 `d6772ad7f7040d2427e430adccfd307335c20bcbee0c4c73dfbf98d8824b63aa`。

## W 安卓虚拟目录的触摸与章节负载

API 26 的 F/V/W/V/F 五组均从正常服务应用导入同一份 75 章本地 EPUB。每组用真实打开与选章采集八个独立帧窗口，另测右侧滚动条拖动、十二次 Tab、按住及取消。F 使用原虚拟列表，V 增加常显可拖动滚动条，W 将安卓章节行收窄为单个按钮和文字。四次打开合计绘制 74 / 20 / 20 / 20 / 77 帧。五组打开的 P95 为 70.123 / 75.299 / 72.943 / 62.000 / 72.826 ms，选章为 56.737 / 69.533 / 55.696 / 57.293 / 52.338 ms。V/W/V 的静止菜单与行像素一致。采样时只有 W 显示 1,846 个变化的按住像素，取消后恢复原图。观察器改为在第 9 章进入第 10 章后以可访问标识重新定位按钮，宽度实际从 327 变为 343 px。首轮的末端几何失败和全部原始图均已保留。可在 `phase6-v-direct-chapter-rows` 运行 `terminal_row.py run`，再用 `reduce_row.py <归档目录>` 复算。五组摘要 `android-20261203T031450.869455Z/short-summary.json` 的 SHA-256 为 `d9c798986efce882b2d85a0cf858a808cef65705c4e8e1acb1448167324488ae`。

同一 W 普通服务诊断 APK 的 SHA-256 为 `556f95a39c624f9cc19ed7dd78723bc8907f782aa235f2ed6f5892256d9f22da`。用冻结的 `chapter_turns` 走原版 / W / W / 原版，每组 20 次，API 26 的 P95 为 77.31 / 72.99 / 81.08 / 74.78 ms；峰值 PSS 为 134,157 / 129,529 / 129,546 / 128,668 KiB。W 的 P95 中位数 77.035 ms，距原版两组上界 77.31 ms 为 0.275 ms，两组配对变化为 −4.32、+6.30 ms。帧耗时和章节峰值 PSS 都满足该次原定章节标准。四臂已归还，保存 164 份原始帧记录、80 份内存采样、84 张正文裁剪。API 26 收据 `phase6-v-direct-chapter-rows/full20/api26/attempt-20261203T032743.402623Z/w-return-f1ae487b157e.json` 的 SHA-256 为 `40509600d8039b7936cf5701901e59b15dcb97dbcc64b3e58053580488928cb5`。两端复跑入口为 `full20/w_chapter.py run --api 26` 和 `--api 37`。此包是 F 分支的单项对照。正式共享组件、合并后的同源双包及全套验收另行记录。

API 37 同一 APK 的四组 P95 为 52.47 / 67.62 / 55.35 / 53.26 ms。两组 W 分别比配对原版慢 15.15 和 2.09 ms，中位数 61.485 ms 超过原版上界 53.26 ms。章节峰值 PSS 为 143,781 / 139,606 / 138,429 / 143,300 KiB，满足内存标准。打开目录各累计绘制 413 / 153 / 156 / 404 帧，开启阶段自身的 P95 为 51.09 / 61.40 / 54.53 / 53.08 ms。W 的帧数减少，API 37 的章节帧耗时仍未通过。两端合计八臂均已还原，W 未采纳为最终候选。API 37 归还和原始回放绑定见 `phase6-v-direct-chapter-rows/full20/api37/api37-attempt-20261203T033728.342704Z/w-return-bda9abffd722.json`，SHA-256 为 `6250c396b905c9343a2448e70f222cf030e2ab95336b3dcba1d56de36f195e4d`。

## R7 冷组的图库卡面、打开与返回

API 37 的三个独立访客进程使用正常服务实现和同一组本地作品。R7 / 仅去掉非图片卡填充的 E / R7 均从坐标 5352 px、同样七张可见卡和边界开始，按同一 898 px、145 ms 命令自然滑动。三臂分别停在 8211、7902、8168 px，共同经过 2550 px。12 次开读内容正确，返回位移均为 0 px。三臂均已还原。每臂的实际输入速度单独核查。

| 981 号作品定位窗口 | 首次 R7 | E | 末次 R7 |
| --- | ---: | ---: | ---: |
| 与系统帧对应的有效帧 | 57 | 57 | 52 |
| 流程 P95（ms） | 78.34 | 95.86 | 112.22 |
| 超过 50.07 ms 的帧 | 24 | 31 | 24 |
| 每帧圆角 / 矩形执行批次中位数 | 3 / 11 | 1 / 8 | 3 / 11 |
| 绘制记录 / 渲染排队 / 提交 P95（ms） | 11.816 / 34.388 / 19.026 | 8.818 / 38.552 / 30.137 | 8.572 / 36.835 / 25.095 |

去掉卡面填充减少了绘制批次，超界帧数增多。产品保留原卡面。实验的签名普通包 SHA-256 为 `543924e62868025e9225a059a0c08b40c9606700d3fd6414f37996deeb0fb64e`。起终点原生树、实际像素、每帧批次、系统跟踪与复跑命令见 `phase6-r7-gallery-fill/start-981/attempts/attempt-20261203T040102.475972Z-1e7b92/RESULT.md`，逐帧和像素汇总 `aligned-skia-and-pixels.json` 的 SHA-256 为 `82222241532d5ea32806d44df20eb48a725eccec53d720cbe6fca3b95fc31e71`。

另一组原版与 R7 的自然滑动保留了两个虚拟 CPU 的调度记录。R7 的五段长 RenderThread 可运行等待合计 198.631 ms，各应用线程在这五段合计获得 6.994 CPU-ms。最长一段为 72.740 ms，其中 system_server 的 CachedAppOptimi 线程在 CPU0 实际运行 52.15 ms。两侧各六段可识别的应用图像解码与两侧长等待的相交时间均为 0。该次样本未给出调整解码并发的依据。跟踪未记录宿主调度。逐段 CPU 时间与查询见 `phase6-cold-981-scheduler/guest-time.json`，SHA-256 为 `034598a27a3dfc1947f45bfda07041fb66129dd448167ecc12eb3951e426db0a`。

回到 R7 实际的完整 20 件冷组，在两侧原版 P95 的 50.07 / 47.02 ms 界线上，R7 共 2969 帧，其中查找作品超界 122 / 191 帧，开读 79 / 86 帧，返回 33 / 37 帧。逐件保留 R7 的帧数，机械换入对应原版的找卡分布，两种替换的全程 P95 仍分别为 52.299、52.548 ms。该计算只用于选择实测动作。其中四件动图开读的实际 P95 为原版 36.146、R7 63.660、末次原版 51.496 ms；在 50.07 ms 线上越界 0 / 12 / 6 帧。开读和返回还需单独验证。完整 20 × 3 个动作的帧数、分布及两种替换算法见 `phase6-r7-cold37/cold20-tail-actions.json`，SHA-256 为 `e0c548fc8d310d8e48d0f5069ff4fc991fda49d588494060a695190539cac4c4`。

## 主机复跑

以下命令在本地工作树根目录的 PowerShell 中运行。`nsh.exe` 与 `runtime` 路径对应本机已安装的固定版本。

```powershell
$nshDir = "$env:LOCALAPPDATA/PixevalNshValidation/pinned-c02c432"
$env:NSH_RUNTIME = "$nshDir/runtime"
node --test mobile-nsh/tests/*.test.mjs
cargo test --locked --manifest-path mobile-nsh/native/Cargo.toml
Push-Location mobile-nsh
try { & "$nshDir/nsh.exe" check } finally { Pop-Location }
```
