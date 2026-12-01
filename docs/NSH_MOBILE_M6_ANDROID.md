# M6 · Android 发布候选复核

## F11 和 F12 的签名候选复核

正式应用 `io.github.pixeval.nativeshell` 从 `f0f8d9e60ce83c4d34dcab5ac0a5eb61dec5f7f9` 的产品代码构建，包含 F12 修复 `e5249f54` 和 F11 正文落盘修复。内部签名 Release APK 的 SHA-256 为 `6218ef1557b1301f7c69c4df2d9505c23bc988e5baea01ccb39f09fc17e1714f`，x86_64，未启用 debuggable。签名通过 v2/v3 校验，证书与旧候选相同。API 26、37 均由 `a0637ee5` 原位升级，并核对了各自已安装 base.apk 的完整哈希。逐项比较 APK 内容，变化为原生库及签名文件，应用字节码和 Android DEX 保持相同。

| 来源 | 两台模拟器实际覆盖 |
|---|---|
| 签名 Release · F12 访客普通队列 | 在访客资料准备两页漫画的暂停记录，只预置第二页的已下载字节。通过普通队列点“恢复”，第一页连接不可达的设备回环端口，界面及持久历史均转为失败。已就绪的第二页字节完整。强停后补入第一份暂存文件，冷启动后用队列的“重试下载”完成，核对 CBZ 两个成员的顺序和原始 PNG 字节。这一流程没有 HTTP 响应服务器，正式应用 UID 的 IPv4、IPv6 出站均被阻断。 |
| 签名 Release · F11 本地 EPUB | 访客从系统文件选择器打开同一份 75 章 EPUB，实际翻页，强停后重新选择该书。新 PID 在 API 26 恢复至第 3 章，在 API 37 恢复至第 12 章，分别对应刚翻到的章节。 |
| 完整离线应用 · F11 已缓存正文 | 修复前 API 26 在“阅读缓存正文”中翻到第 3 页，强停前只有一次正文请求；冷启动立即读缓存却提示没有正文。重新在线打开相同正文，两种书签响应都不含页码，仍从本地恢复第 3 页。修复将该小说写入现有资料磁盘缓存并等到写入完成再显示。修复后在 API 26、37 重复相同步骤，冷启动的缓存阅读器直接显示第 3 页且没有追加正文请求。 |
| 完整离线应用 · F12 受控超时 | 同一漫画的一页连续三次收到本地合成 504，另一页持有传输槽等待响应头。界面保持下载中并显示 504 详情，另一页完成才显示组失败。点“重试下载”只重新请求失败页，工作最终完成。 |

完整离线应用的 SHA-256 为 `8d7a8d48137e826b637f50355ee818a9845fbec9bf68dff93eb4cffa66226c95`。每个固定响应用例首次交互前，均从设备拉回独立测试包，比对 SHA-256、确认内置传输标记，并核对测试 UID 的 IPv4／IPv6 OUTPUT 首条拒绝规则。正式包和离线包各自归档了 x86_64 符号；两者均无 GNU build ID，分别重新 strip 后与包内 ELF 完全一致。主机 Rust 回归通过缓存 13 项、下载 39 项、移动端在线小说 3 项。

本轮关闭 F11 已缓存正文的重启问题及 F12 修复的签名包定向复核。实网 Pixiv 建队、下载和跨客户端云书签仍需授权；完整矩阵的其他实网条件与发布权限见下表。ARM64 真机和 iOS 沿用未测状态。证据位于 `%LOCALAPPDATA%\PixevalNshValidation\evidence\release-0611d0aa`。其中 `packages.json` 记录制品、符号和共同源码，`validation.json` 关联基线、逐台结果、截图、CBZ 和请求日志。正式包设备脚本提交为 `c7118aae`。早期准备暂存 PNG 时遇到二进制输入截断和 SELinux 标签不一致；最终用例在交互前校验预置页面哈希及标签。API 37 的一次文件选择器操作还遇到 ADB 中断，成功重跑后才计入。原签名 APK 与失败尝试均已保留。[正式包回归](../mobile-nsh/tests/release_queue_reader.py) · [强停复现](../mobile-nsh/tests/novel_cache_restart.py)

在保留的两台 root AVD 上，可从仓库根目录复跑。先选新输出目录，依次安装两个不同包名的应用，每台设备串行执行。

```powershell
$base = "$env:LOCALAPPDATA/PixevalNshValidation/evidence"
$e = "$base/release-0611d0aa"
$py = "$base/m6-a0637ee5/tools-venv/Scripts/python.exe"
$release = "$e/Pixeval-f0f8d9e6-internal.apk"
$offline = "$e/fixed-offline/Pixeval Offline Fixture.apk"
$sha = '6218ef1557b1301f7c69c4df2d9505c23bc988e5baea01ccb39f09fc17e1714f'
if ((Get-FileHash $release).Hash -ne $sha) { throw 'Wrong Release APK' }
if ((Get-FileHash $offline).Hash -ne '8d7a8d48137e826b637f50355ee818a9845fbec9bf68dff93eb4cffa66226c95') { throw 'Wrong offline APK' }
$run = "$e/replay-$([guid]::NewGuid())"
foreach ($dev in 'emulator-5594','emulator-5572') {
    adb -s $dev install -r $release
    if ($LASTEXITCODE) { throw 'Release install failed' }
    & $py -B -X utf8 mobile-nsh/tests/release_queue_reader.py $dev $release $sha "$run/$dev-release"
    if ($LASTEXITCODE) { throw 'Release regression failed' }
    adb -s $dev install -r $offline
    if ($LASTEXITCODE) { throw 'Offline install failed' }
    & $py -B -X utf8 mobile-nsh/tests/novel_cache_restart.py $dev $offline "$run/$dev-cache"
    if ($LASTEXITCODE) { throw 'Cached reader regression failed' }
    & $py -B -X utf8 mobile-nsh/tests/profile_ownership.py $dev $offline "$run/$dev-group" group
    if ($LASTEXITCODE) { throw 'Queue timing regression failed' }
}
```

## a0637ee5 候选的 F01–F18 矩阵

前一候选按[正式计划](NSH_MOBILE_PLAN.md)的 F01–F18 核对 M1–M5，并在两台 x86_64 模拟器复核 M6。API 26 使用 `emulator-5594`，API 37 使用 `emulator-5572`。主应用为 `io.github.pixeval.nativeshell`，签名 APK SHA-256 为 `a0637ee52da103d3fc7db279855cf99ed7328f9282301f0a610b1d53785091f1`。构建代码来自 `c57d61c0`，包含 `10c80c14`。逐台核对了已安装 base.apk 的哈希，v2/v3 签名验证通过。[签名、升级和阅读器对照](NSH_MOBILE_ACCEPTANCE.md#窄屏-epub-工具栏的签名包对照)

| 阶段与项目 | a0637ee5 候选包的模拟器入口 | 固定响应、主机及历次证据 | 真实服务条件 |
|---|---|---|---|
| M1 · F01 账号 | 两端从访客资料发起浏览器授权，两次取消或系统报告浏览器不可用后仍可重试。 | 完整离线应用在两端用系统凭据库切换两个合成 UID，从账号页读、改并重新读取 AI 显示状态，复制 UID 并打开对应主页。既有独立 Android Keystore 夹具验证重启、轮换与移除。后续用完整离线应用在两端重建 Activity、切号并释放旧账号的同一作品响应，也验证固定 401 后重新登录、恢复 UID 与读回 AI 设置。[时序证据](NSH_MOBILE_ACCEPTANCE.md#android-账号与分页时序回归) | Pixiv 正常授权回调、令牌失效与轮换、账号级 AI 设置回读。 |
| M1 · F02 导航 | 两端冷启动和重复系统文本分享。固定的两条稍后再看记录从手机单栏及平板双栏进入详情并返回。 | 两端完整离线应用在搜索的 17 个作者中滚动到最后一位，进入作者、投稿漫画和漫画详情再逐级返回。选中作者的坐标、关键词和搜索类型保持一致。两端另在 1180×820、160 dpi 的已登录双栏选择两件作品；从第二件打开作者再返回，右栏仍是第二件，左栏保留两项。两端还从访客冷启动接收系统分享，账号页收到重复分享后切回保存的合成账号，详情只请求一次，一次返回即回首页。旧签名包另测长整数作者 ID 和宽屏右栏返回。 | 实网授权回调与第三方实际分享来源。 |
| M2 · F03 发现 | 两端切换私密关注、榜单分类和默认值，重启回读。 | 两端完整离线应用分别测试推荐、榜单、发现新作、关注新作、好 P 友作品。每个来源的第二页先返回 403，保留原卡片，再按同一游标重试并追加新卡；切换周榜另验证空榜提示。当前主机 Rust 回归独立核对五种请求。后续在两端分别延迟公开关注和日榜的第二页，切至私密关注或周榜后核对旧页丢弃。[时序证据](NSH_MOBILE_ACCEPTANCE.md#android-账号与分页时序回归) | 实网分页、空榜和访问权限。 |
| M2 · F04 搜索 | 两端实际提交访客搜索，选择人气排序时读到会员权限提示。 | 完整离线应用在两端使用同一关键词，普通账号先读到权限提示，合成会员发出一次 popular_desc 请求并打开固定结果，然后切回原账号。当前主机回归还核对桌面／移动插画查询参数、日期约束及小说会员筛选。 | 真实普通及会员账号与桌面同条件对照。 |
| M2 · F05 作品操作 | 两端从稍后再看打开两条固定记录，核对窄屏返回及平板列表保留。两端均切换私密收藏／未分类。 | 完整离线应用在两端从固定作品的详情界面加入、移除稍后再看；独立收藏组件在两端核对私密标签保存、403 后保持旧值、退出详情后丢失回执时回读，以及写入次数。当前主机复核批量操作的选择、确认、取消与资料隔离。 | 收藏、关注、批量操作跨真实客户端回读。 |
| M2 · F06 作者和系列 | 两端从首页进入特辑、选择教程、进入访客账号页后返回原分类。 | 完整离线应用在两端从作品进入对应作者，展开和收起简介并返回同一作品。主机另测本人私密关系、来源类型及系列最新作品链接。 | 真实关注关系、追更、特辑文章与受限收藏。 |
| M2 · F07 评论 | 两端从插画与小说的访客详情进入账号页并返回同一作品。访客停在登录入口。 | 两端从作品详情进入主评论和子回复第二页，取消删除、收到 403 保留、成功后移除。补充离线包在两端从详情发送含内联表情的文字、再发一枚贴纸，共两次写入、两次刷新。评论列表截图同时检出两种预设图像的像素颜色。独立评论编辑器还在回执丢失后核对写入次数、草稿及手动恢复。API 37 在启用 TalkBack 和触摸探索时从详情打开线程、回复并两次返回，逐项检查无障碍焦点和结果。已有 Rust 固定请求覆盖 140 字、表情及贴纸。 | 线上发表、回复、删除与他人账号权限。 |
| M2 · F08 作品流 | 双尺寸稍后再看验证列表及所选详情。 | 两台模拟器的独立 WorkGrid 在固定 100+20 件作品上核对追加坐标、过滤、排序、旋转与密度。 | 在线结果与桌面排序、筛选、分页的等价性。 |
| M3 · F09 画廊 | 两端在 CBZ 阅读器旋转、镜像、切换工具栏、页边翻页，并通过系统文件选择器保存当前页、核对 PNG 字节。 | 旧签名包验证原图像素和自动播放停止。两端完整离线应用另验证切号时先接受新资料像素，再丢弃旧资料已经解码的原图。 | 在线相邻作品和原图服务。 |
| M3 · F10 Ugoira | 两端各打开一次 240 帧样本，切后台再定位。缺失成员、坏帧、重新打开有效输入与两个帧色均有检查。 | 大帧数重开与分配追踪来自旧包。180 次混合长测属于 `7c057f8d`。 | 真实在线元数据、资源可用性。 |
| M3 · F11 小说 | 同一候选包此前在两端默认和两倍字号完成前后翻页、目录与字体选择。 | 完整离线应用在两台设备从详情打开两本系列小说，云书签响应定位至第 2 页，翻至第 3 页后仅一次写入，并往返至另一篇的第 1 页。旧包另有段落位置恢复和章节帧时。后续两端在同一正文上分别恢复两个合成账号的段落，并释放旧账号迟到的书签回执。 | 在线相邻作品和跨客户端云书签回读。 |
| M4 · F12 队列 | 两端在普通队列启动 ZIP、CBZ 后置于后台，由回环 HTTP 提供三页输入。删除单个队列文件时先取消，再确认，核对相邻文件与任务历史。 | 旧包另有掉网、新网络重取中断页、授权目录与私有卷满盘恢复。两端离线包包含产品修复 e5249f54，验证切号后在途下载归属，以及一页连续 HTTP 504、另一页仍活动、最后单独重试失败页的完整时序。[回归与包哈希](NSH_MOBILE_ACCEPTANCE.md#android-双资料数据归属与多文件下载) | 从真实 Pixiv 作品建立队列。 |
| M4 · F13 格式 | 两端候选包经队列产出 ZIP、CBZ，经系统文件选择器导出小说 EPUB、HTML、Markdown、TXT。主机拉回成品，用 MuPDF 独立渲染归档与 EPUB、HTML，并核对原页字节、颜色、章序和文本。 | 历次设备测试另有 GIF、APNG、WebP、原始 Ugoira ZIP、系统编码 MP4 及覆盖策略。 | 实网作品和图片资源。 |
| M4 · F14 订阅 | 两端由管理页新增访客订阅、重启回读、取消退订后再确认移除。 | 完整离线应用在两台设备通过管理页订阅合成作者，三轮新增 1、1、0 项；各两份小说正文只取一次并逐字节核对。当前主机测试另验证作者和系列中断后只补缺件、重启保留历史。旧包验证系统定期同步。 | 真实作者、收藏与系列更新。 |
| M5 · F15 以图搜图 | 两端通过系统选择器选图，再次取消后仍保留原图。缺少密钥时有提示。 | 完整离线应用在两端通过 Android 文件选择器提交样本，依次得到 429、无匹配和 Danbooru 结果；来源先返回 404，再能查看原图与下载入口。只验证响应处理。 | 实际 SauceNAO 同样本与桌面对照、供应商配额和真实来源站的数据及可用性。 |
| M5 · F16 定制 | 两端拖动首页卡片、修改作品类型，重启核对顺序和参数，打开来源并恢复默认。 | 历次主机验证 19 种来源参数映射、无效 YAML 等情形。 | 登录后的 19 类来源及其分页。 |
| M1/M5 · F17 设置与无障碍 | 两端切换目标平台、保存并重启，读回冷却时间并恢复原平台。两端取消、应用并恢复 settings.yaml 导入，重启后生效；四语帮助与法语筛选示例可打开。此前本包还在 API 37 的两倍字号下用 TalkBack 真正聚焦、翻页、选择目录并返回。 | 历次包另测代理、缓存、配置及四语界面；平板外接键盘路径见原记录。 | 真实账号与网络服务条件下的四语写操作。 |
| M4 · F18 系统集成 | 两端冷、热启动接收系统文本分享；插画、小说、用户及小说系列从系统分享读回，再粘贴链接打开原 ID。漫画当前页经系统文件选择器另存并校验原图。 | 完整离线应用的跨登录分享续跳见 F02。两端另用无网络权限的独立接收应用，在切到另一资料并再次分享后才读取原 URI，哈希与原资料一致。旧签名包另测相册权限撤销、冷／热接收私有 URI 及目录重新授权。 | 真实账号与外部应用联调。 |

## 复跑与归档

本机证据目录为 `%LOCALAPPDATA%\PixevalNshValidation\evidence\m6-a0637ee5`。生产候选和旧包保存于同一根目录的 `candidates`。完整的过去设备、主机测试和对应提交保留在[逐项核验记录](NSH_MOBILE_ACCEPTANCE.md#逐项核验记录)。Android ARM64 真机和 iOS/iPadOS 本轮未运行。API 26 镜像未装 TalkBack，实际读屏证据来自 API 37；未采样合成语音输出。F19 仍按计划列为后续。

固定服务测试从指定 Git 修订导出单独的源码副本，复用 `App.tsx`、Rust 客户端、解析器和系统凭据库。测试包 `io.github.pixeval.tests.offline` 的 HTTP 传输只读取其私有目录中的预设响应，未匹配的请求返回 404。它有独立的应用 ID、签名与数据目录。凭据、帖子、配额和权限响应都是合成数据。三个独立组件 APK 分别复用收藏、评论编辑器与作品网格，全部包的 SHA-256 和应用字节码哈希记录在 `packages.json`。

首次完整夹具打包时，定制 Cargo 将新库写进生成的工作区，NSH 从外部 `CARGO_TARGET_DIR` 取了旧的生产库。该无效 APK 的 SHA-256 为 `21b1e26a5919b797bd44019a6779b5e3aba1e94150e49a463c2148a08ed50ab9`。API 26 一次使用生成的 40×24 PNG 和虚构密钥提交后收到密钥无效的反馈，本地请求记录为空。这次提交走了生产客户端的请求路径，服务端是否收包无法核验，结果作废。修正后的夹具 SHA-256 为 `fe4d6e000d45dc883a6a1b3442aa9649f064fff9d6054500f11efd7ea09813cd`。当前构建脚本还逐字节对比生成目录与 APK 内的 ELF。设备脚本检查已安装 APK 内的传输实现，运行时仅阻断该测试 UID 的 IPv4、IPv6 出站连接，并核对本地请求记录。保留两个有效夹具的源码、APK、剥离后的 ELF、符号与核对结果。用于图片字节响应的补充包 SHA-256 为 `1afd92363cec195e359894ffc4c7b235a5f7e60791b75ab3ef047e7464808683`，它与第一份有效夹具的应用字节码和 DEX 相同。原始日志保留。[构建入口](../mobile-nsh/tests/offline_candidate.py) · [设备回归](../mobile-nsh/tests/offline_social.py)

### 退出条件与归档范围

签名候选的安装、升级、旧包回退材料与窄屏阅读器记录保存在相邻的 `reader-toolbar-10c80c14`。当前候选和 `7c057f8d` 的 x86_64 原生库字节相同，原候选的符号核对记录为 `reader-toolbar-10c80c14/symbols.json`。旧包 180 次混合长测的样本、帧数据与符号保存在 `mixed-180-7c057f8d`。本轮 F10 是功能复核，未追加性能长测。

设备回归提交为 `2b1579da`、`861825fa`、`143485c9`。`avds-after.csv` 核对了两台设备恢复原窗口、字号、辅助服务设置及测试 UID 防火墙状态。本地证据包中的 `installed-packages.csv` 记录两台设备的 API、ABI、包名和已安装哈希；`m6-android-passes.csv` 按 F 编号关联设备、被测包、场景和原始日志。每个批次 CSV 保留退出码与 UTC 时间，失败尝试原样保留。文件大小与 SHA-256 位于 `manifest-sha256.csv`，不含临时编译目录和 Python 虚拟环境。固定服务请求在同名 TSV 中；`subscription-output-bytes.csv` 为四个真实落盘文件的字节核对。当前 Windows 主机上，移动壳 Rust 集成与单元测试共 92 项通过，订阅恢复测试 1 项通过，JavaScript 测试 20 项通过。

M1–M5 的实现入口已经逐项对照正式计划和既有验收记录。上述签名候选复核基于其归档包。后续 F12 修复 e5249f54 已在两端完整离线应用验证，原主应用候选 a0637ee5 早于该修复。新候选的定向验证见本页 F11 和 F12 一节。正式服务仍须由具有相应权限的验证人员核对 OAuth 正常回调和令牌轮换、跨账号及桌面的读回、真实资源及订阅更新、SauceNAO 配额与来源数据。M6 发布流水线及商店发布由具备分发权限的维护者决定，本次只执行内部候选验收。四语和无障碍证据覆盖记录中列出的具体页面与操作。

### 在保留的模拟器上复跑

以下 PowerShell 命令从仓库根目录执行。两个序列号分别为 API 26 与 37；同一台设备应串行运行界面用例。使用项目验证环境中的 Android SDK、ADB、Python、Pillow 和 PyMuPDF，先检查已安装包的 SHA-256 与本页记录一致。

```powershell
$base = "$env:LOCALAPPDATA/PixevalNshValidation"
$proof = "$base/evidence/m6-a0637ee5"
$python = "$proof/tools-venv/Scripts/python.exe"
$serial = "emulator-5594"
& $python mobile-nsh/tests/social_flows.py $serial guest
& $python mobile-nsh/tests/manga_archive.py $serial --background
& $python mobile-nsh/tests/novel_export.py $serial --render
& $python mobile-nsh/tests/page_gestures.py $serial
& $python mobile-nsh/tests/page_gestures.py $serial --export
& $python mobile-nsh/tests/settings_transfer.py $serial
```

模拟服务用例需要启用 root ADB 的专用 x86_64 AVD。脚本在启动前验证装入设备的原生库，逐个核对包的 UID 专用防火墙规则，并归档实际请求方法、路径、命中的固定响应和状态码。运行前为本次记录建立新目录。

```powershell
$results = New-Item -ItemType Directory -Path "$proof/replay-$([guid]::NewGuid())"
adb -s $serial install -r "$proof/fixtures/offline-verified/Pixeval Offline Fixture.apk"
& $python mobile-nsh/tests/offline_social.py $serial "$results/social.tsv"
foreach ($case in 'membership','navigation','tablet','resume','feeds','novels','subscriptions','images','profile') {
    & $python mobile-nsh/tests/offline_social.py $serial "$results/$case.tsv" "--$case"
    if ($LASTEXITCODE -ne 0) { throw "Failed $case" }
}
adb -s $serial install -r "$proof/fixtures/offline-media/Pixeval Offline Fixture.apk"
& $python mobile-nsh/tests/offline_social.py $serial "$results/media.tsv" --media
# 已安装 TalkBack 的 API 37 镜像需要预装上述任一有效夹具
& $python mobile-nsh/tests/offline_social.py emulator-5572 "$results/talkback.tsv" --talkback
```

重建独立夹具用 `python mobile-nsh/tests/offline_candidate.py e605e49d <新源码目录> <新APK目录> --nsh <固定版nsh.exe>`，使用项目锁定的 Android NSH 运行时。组件包的入口为 `mobile-nsh/tests/fixtures/{Relations,CommentEditor,WorkGrid}.tsx`，安装对应 APK 后分别运行 `social_flows.py SERIAL relations`、`social_flows.py SERIAL comments`、`work_grid.py SERIAL --languages`。主机补证使用 `cargo test --locked --offline --manifest-path mobile-nsh/native/Cargo.toml --tests -- --test-threads=1` 和 `cargo test --locked --offline --manifest-path crates/pixeval_native/Cargo.toml --test mobile_subscription_recovery`。
