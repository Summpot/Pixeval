# M3E 执行台账

## 2026-11-07 夜间轮次起点与恢复

首次开始 19:15，完成计划/台账/依赖盘点后于原生窗口绑定时被中断，未修改受版本控制文件；该段和后续等待不计入连续执行时长。用户于 22:28（Asia/Shanghai）要求继续。HEAD `da251010`、当前迁移分支和干净工作区重新核验；原隔离进程已不在。SDK 使用既有独立 10.0.401；Avalonia 12.1.5、M3E `859a69e5`、AutoSettingsPage `dd3ab795` 与全部 gitlink 未改。沿用前版 Windows/Linux 各 400/400，不先重复未变代码的全套测试。

证据根目录 `artifacts/m3e/2026-11-07-night/`。新版 computer-use 通道下创建新的隔离进程（48184），窗口激活、真实截图、鼠标导航和键盘输入均成功；早前工具阻塞不再作为当前全局阻塞。只操作该宿主 `native-resumed/data/`，未登录真实账号、读取个人配置或修改其他工作区。窗口通过自身关闭按钮退出并确认从窗口列表消失。

## 2026-11-07 夜间批次收尾

时间：22:28 恢复执行，23:30 收尾，执行窗口约 62 分钟。中途一次 Escape 停止桌面通道，用户要求继续后恢复；短暂停顿不计实质工作，19:15 的早先盘点段也不计本次窗口。后续发现计划并行新增了默认不占用桌面、集中记账等规则，停止开启新的桌面验收，余下全部使用后台验证。

| 功能单元 | 提交 / 结论 |
| --- | --- |
| 标签提交/候选否决 | `808e946e`；P00.05u 自动契约通过，原生候选/IME 待验收 |
| 固定扩展原生入口与首组验收 | `e27b6614`；P00.04d 限定子集通过 |
| 颜色预览与分量标签 | `7b020bd6`、`bcc3005a`；P00.05v/w 通过，不替换专用控件 |
| 双窗口登录所有权 | `e58daf58`；P00.05x 离线成功/失败迟到通过，平台 OAuth/刷新竞争待验收 |
| 离线页面 CI | `c7eeb4da`；导航/搜索/参数/登录四种模式加入既有双平台工作流，失败退出码传播，上传日志/图片/契约文本，不上传隔离账号/设置目录 |
| IP 输入与旧重复提示 | `471dcde6`；P00.05y 的浅深键盘、值保留和换源契约通过 |
| 兼容规则审计 | 本批最后提交（由 Git 历史定位）；P00.05z 保留当前四条必要规则，补自动对照并校正旧版本注释 |

新增 IP 证据：`ip-list-before.log` 复现修改地址后旧重复错误仍显示。只在输入改变、条目换源和成功删除后清除旧提示；解析/规范化、集合格式、网络策略及控件均保留。四个参数化用例覆盖 Tab/Shift+Tab、IPv6、禁用规范化、撤销、只读、清空、无效添加、重复拒绝和换源后删除不影响旧集合；Windows/Linux 相关各 18/18。订阅只连接控件自身和它持有的子控件，无外部集合订阅、后台任务或额外设置模型；未声明长期内存/原生输入设备已验收。

兼容审计：`MaterialCompatibilityTest` 在同一完整主题中移除兼容 Styles 做对照，确认当前 M3E 仍将 24 DIP BodyLarge 行高传给 32 DIP 文本和回退 TabStripItem；启用兼容后文本自动行高、标签 14/20 DIP 正常，浅深均通过。两条颜色规则的失败/修复证据见 P00.05v/w。没有删除必要兼容样式，也没有新增全局视觉规则。此为 P01.04 的基线准备，不表示整个主题阶段完成。

最终验证：Windows/Linux 完整测试各 **418/418，0 失败、0 跳过**，两个最终进程退出 0；最终 Release 构建均 0 错误/201 个既有警告，未屏蔽警告。证据目录为 `windows-final/`、`linux-final/`（桌面 Debug、依赖/SDK、首轮 412/412）；`windows-ip-final.log`、`linux-ip-final.log`（IP 修复后各 416/416）；最终源码使用 `windows-final-source*`、`linux-final-source*`。重跑均对应新增产品修改/测试，不重跑无关性能基准。Windows 系统 Temp 权限问题仅通过本次子进程 TEMP/TMP 隔离解决，未修改机器 ACL。

页面契约：Windows `offline-ci-windows/` 与 Linux `linux-final/` 的 navigation/search/search-options 分别 10/12/9 组（高级搜索含 19 个真实引擎请求）；login 两平台各 8 组；固定原生扩展两平台 15 个接口/8 类设置、文件重载及退出均通过。工作流 YAML 已解析、Windows 同等 PowerShell 循环实际通过；远程 CI 未运行，Linux 本机为同等 Bash 命令。SDK 10.0.401、Avalonia 12.1.5、全部 gitlink 未改；11 个本轮 C#/XAML 文件在 Windows 与 Linux 验证树 SHA-256 一致（`source-comparison.json`）。

仓库交接：全部本轮功能本地提交，不推送/发布。并行产生的计划规则修改原样留在工作区；发现误入登录提交后，只重新整理刚创建的本地提交索引，将它们与自己的改动分离，保留文件内容（最终登录提交为 `e58daf58`）。最终计划提交只包含本轮 y/z 状态条目及兼容资源/SDK/CI 现状校正，不包含并行规则修改。所有本轮原生窗口已通过自身关闭入口退出；不修改其他工作区。

未覆盖/下一步：P00 整体仍在进行；IME、DPI/触摸/读屏、原生 OAuth/自动刷新竞争及完整扩展安装/导出仍单列。现有局部资源/输入基线已可供后续独立功能单元使用，按工作区更新后的具体契约依赖选范围；不把原生矩阵缺口视为全部后台工作的阻塞，也不把本次通过推定为全局主题迁移完成。

## P00.05u：标签输入的单次提交与候选否决

状态：待验收（自动契约通过，普通标签有 Windows 原生证据，完整候选指针/IME 矩阵待补）；关联 F03/F23/F24，基线 `da251010`。

契约：保留现有 TokenizingBox、AutoCompleteBox、集合绑定与命令；普通 Enter 一次添加、空 Enter 不添加；Unicode/emoji 和多字符分隔符保留未提交后缀；重复项消费但不重复通知；只读/固定长度集合不消费输入；Backspace 先编辑文本、空输入再删除，删除按钮与键盘共用否决；选中候选只调用一次 TokenAdding，拒绝不改成字符串重试，成功使用事件转换后的 Item 并清空候选和输入。

证据与修复：首轮 7 项中 6 过、候选否决失败（`token-input-before.log`，被拒绝对象转成原文本写入集合）。Enter 对已选候选单独处理并消费事件，不再落入普通文本提交。补测成功路径发现 AutoCompleteBox 在 SelectedItem=null 时恢复旧文本（`token-final.log`）；将清空输入移到解除选择/关闭弹层之后。原有专用控件、数据类型、去重规则、最大数量和分隔符算法均保留。

验证：9 个输入场景（含两组浅深参数）与既有 TokenizingBoxLifetime/MaterialWrapper/KeyboardShortcut 合计 25/25，0 跳过（`token-selection.log`）；Release 构建 0 错误，既有警告保留（`token-selection-build.log`）。初次 CLI 筛选参数不支持，改用现有 MTP 的 `--filter` 后实际执行，未把帮助输出算测试通过。相关 C# whitespace 格式化、diff --check 通过；无 XAML/资源变更。

原生基线：`native-resumed` 使用修改前已构建宿主，在浅色真实外壳通过设置→浏览→固定标签，输入 `迁移验证 🌸,second,unfinished`，观察两项与剩余输入；Enter 添加第三项，Backspace 删除第三项，重复 `second,` 不重复添加，焦点持续留在编辑器。正常退出后 YAML 精确保留两个标签。这验证未改的普通输入分支，不冒充候选修复的原生复测；真实截图在本次工具记录中，未伪造 headless 图片为原生证据。

性能/生命周期：仅调整同步提交/清理顺序，无新增任务/订阅；既有弱事件回收用例通过。没有做 GPU/长期内存测量。IME 组合、候选鼠标、DPI/触摸/读屏及复杂重入仍未覆盖，P01 门控保持。回退仅本步骤提交，持久化格式无需回退迁移。

提交：`808e946e`（`fix: honor token suggestion veto and clear committed input`）。补充 Linux：独立树同步本步两个源文件，SDK 10.0.401 Release 构建 0 错误/201 个既有警告，相关 25/25（`linux-token-build.log`、`linux-token.log`）。下一步：给隔离原生宿主显式注入固定官方扩展，补日期/小数/基础编辑器真实输入与浅深主题验收。

## P00.04d：固定扩展的原生桌面验收入口与首组结果

状态：已验收（仅本文所列 Windows 固定操作子集；P00.05k/l/s、F24 完整矩阵仍待验收）。关联 F01/F03/F23/F24。基线 `808e946e`，只修改非发布的验证宿主参数，不修改产品或依赖。

实施：`ui <新目录> [固定库]` 复用现有 extensions 模式的库存在检查与单库复制，在初始化 App 前放进该次隔离 Extensions 目录；extensions 仍强制需要库，其他模式不接受第三参数。宿主 Release 构建 0 错误/205 个既有警告（`native-fixture-host-build.log`）。通过真实设置页注册组进入八类编辑器，没有新造演示页面。

原生操作（进程 43196，`native-extensions/`）：

| 范围 | 实际输入与观察 |
| --- | --- |
| 日期 | 原值 `2025-02-07T08:00:00.0000000+08:00` → `2025-02-07T05:30:00.1234567+05:30`；追加 invalid 出现完整本地化错误/红色下划线；Ctrl+Z 恢复正确值并去掉错误 |
| 小数 | 1.5 正确显示；Ctrl+A 输入 2.75，Up 按固定 0.25 步长变为 3；离开焦点后仍为 3 |
| 枚举 | 鼠标展开显示 Disabled/Preview/Enabled，点击 Preview，弹层关闭且焦点回 ComboBox；重新进入仍为 Preview |
| 颜色 | 打开真实 ColorPicker，RGBA 十六进制页输入 `11223380`、Tab 提交，R/G/B/A 分别为 17/34/51/128；Escape 关闭且焦点回按钮 |
| 主题/布局 | 从真实应用设置切深色，重新进入扩展页保留值；浅色/深色、最大化与 802×601 窗口均实际观察；深色日期追加 x 的错误说明在滚动到底后两行完整可读 |
| 保存/关闭 | 保持无效日期后关闭窗口，确认进程窗口消失、stderr 空；YAML 仍是最后合法日期（完整 ticks/offset）、scale=3、mode=1、color=2148606515（0x80112233）、Theme=Dark |

证据：工具记录中的原生截图/AX 状态、`native-fixture-hash.json`、`native-extensions-stdout.log`/`stderr.log`、隔离 YAML。更新说明曾因网络慢在编辑中迟到显示；观察到焦点变化后先关闭说明并重新确认输入焦点，没有把发给错误焦点的按键算通过。初次设置点击缺坐标映射，刷新窗口截图后恢复；未因此修改产品。

发现：ColorPicker 弹层能够修改颜色，但关闭后的按钮始终显示 Material 普通按钮/箭头，看不到当前色块；浅深均如此。颜色页的 RGB/HSV 标签亦有局部裁切。与日期/小数的自动通过结论分开记录，下一步以固定资源模板/行为用例定位，不宣称颜色完整视觉已通过。

生命周期/性能：两个原生宿主均由窗口关闭入口结束，未崩溃，无新生产订阅/任务；不等价于长期内存/GPU 测量。未覆盖系统剪贴板、IME 组合、DPI 切换、触摸、读屏设备、原生 OAuth、所有扩展安装/导出，也未据此解除 P01 门控。

提交：`e27b6614`（`test: enable isolated native extension UI acceptance`）。下一步：颜色选择器的专用模板被 M3E 通用按钮覆盖的问题。

## P00.05v：颜色选择器当前值预览

状态：已验收（当前色块与所列行为子集），不等价于全部颜色弹层/平台矩阵；关联 F01/F03/F23。基线 `e27b6614`。中途用户 Escape 停止电脑操作后按要求暂停；用户再次要求继续，重新核对三项未提交文件与隔离进程后完成本步，等待不计工作时长。

证据：新增 ColorPickerThemeTest 在修改前断言当前颜色 Border 实际为 `0×0`（`color-before.log`）。M3E ButtonContentRow 将带尾图标的内容按自然尺寸排列，而 Avalonia ColorPicker 的色块只有 Stretch、无自然尺寸。仅捕获 Fluent DropDownButton 主题并通过 `ColorPicker /template/ DropDownButton` 限定作用域，保留原 ColorPicker、Flyout、颜色转换与绑定，不改通用按钮、子模块或依赖。

验证：浅深主题、实色/半透明改变后色块两轴至少 16 DIP；扩展到 MaterialThemeIntegration/MaterialWrapper 共 21/21（`color-fixed.log`），Release 构建 0 错误。另补空格打开原有 Flyout 的断言，1/1（`color-popup.log`）；首次测试参数遗漏的编译错误已修正，没有弱化断言。XAML-Styler 与 C# whitespace、diff 检查通过。Windows/Linux 完整回归将在本轮公共资源修改结束后执行。

原生：`native-color-preview` 的真实设置页已出现蓝色色块；打开分量页输入 RGBA `11223380`，确认 R/G/B/A=17/34/51/128；Escape 关闭后焦点回原按钮，滚动到该条目观察到半透明色块。窗口正常关闭，YAML 保留 uint 2148606515。最初 AX 主树未包含弹层，误疑打开失败；后续截图的独立弹层区域证明其已打开并可编辑，未根据不完整 AX 判定产品失败。真实截图在工具记录，日志/YAML 在忽略的证据目录。

性能/生命周期：只保留现有主题资源引用，无新业务实现、事件订阅或任务；未测长期工作集/GPU。原生本次为浅色，深色自动布局通过；RGB/HSV 仍有可见裁切，将作为下一独立步骤；DPI/触摸/读屏不标为已验收。回退仅本提交，无设置格式迁移。

提交：`7b020bd6`（`fix: preserve the native color picker preview layout`）。

## P00.05w：颜色模型标签的可读布局

状态：已验收（指定原生部件），关联 F01/F03/F23；基线 `7b020bd6`。原生 ColorPicker 的 RGB/HSV 标签可见裁切；新增失败断言记录 32 DIP 行中，20 DIP TextLayout 只获 12 DIP 标签高度（`color-label-before.log`）。

实施：只对上游两个命名 RadioButton 设置 Padding=8,0，保留其现有 M3E ToggleButton 主题、颜色/选中状态和原生 ColorModel 绑定。首次选择器限定 ColorView 模板祖先，只修好独立视图；弹层已移入不同树，测试仍失败（`color-label-fixed.log`），最终以该专用模板的两个部件名限定，不改变通用 RadioButton/ToggleButton。没有复制模板或更换行为控件。

验证：新增独立 ColorView 与 ColorPicker 弹层两例，浅深均检查两个标签非空、完整 TextLayout 与控件边界；真实空格切换 RGB/HSV 更新 ColorModel，当前颜色精确保持。连同色块/MaterialTheme/MaterialWrapper 共 23/23（`color-label-final.log`），Release 构建 0 错误（`color-label-final-build.log`），宿主增量构建 0 错误。XAML-Styler、C# 空白及 diff 检查通过。

原生：新隔离宿主 `native-color-label`（进程 51056）从应用设置选择深色，802×601 窗口打开颜色分量页；截图确认 RGB/HSV 文字完整。鼠标切 HSV 后 H/S/V/A=220/75/80/100，十六进制仍 3366CCFF，切回 RGB 后 Escape 关闭，焦点返回颜色按钮；深色当前色块亦可见。由关闭按钮退出，窗口列表确认消失。浅色自动通过；真实浅色修复后截图、DPI/触摸/读屏仍未覆盖，不能由深色结论推定。

生命周期/性能：只有局部布局值，无新对象模型、订阅或后台任务；完整双平台回归随本轮最终资源验证执行，不重复无关列表性能。P00/P01 门控保持。

提交：`bcc3005a`（`fix: keep color model labels readable in compact rows`）。Linux 相同 23/23、Release 构建 0 错误/201 个既有警告（`linux-color.log`、`linux-color-build.log`）。后续优先补两个登录页面共享客户端时的取消/迟到响应契约。

## P00.05x：跨登录页面的尝试所有权

状态：待验收（离线双窗口自动契约通过；平台 OAuth/自动 token 刷新竞争未覆盖），关联 F05/F06。基线 `bcc3005a`，Mako/其他依赖未改。

证据：扩充既有 login 宿主，新建两个真实 Window/LoginPage，共用应用客户端；旧请求尚未返回时第二页登录，旧请求没有取消、旧页面仍忙碌（`login-multi-before.log`）。每页自己的取消标记不足以保护全应用共享的客户端。

修复：LoginPage 在 UI 线程记录当前登录页面，新尝试同步取消前一页面；取消清除旧所有权/忙碌状态，异步 finally 仍只处理其原尝试，CTS 终结后释放。卸载通过同一取消方法处理；完成/取消均清除全局页面引用，避免静态引用长期保留页面。空刷新令牌在尝试开始前拒绝，不取消其他窗口有效登录。原生 OAuth 回调沿用同一尝试取消守卫，没有增加第二套认证或改动账号格式。

验证：Windows `login-multi-final` 与 Linux `login-multi-night` 各 8 组通过，包括浅深单页已有 6 组、双窗口旧成功/旧失败两组；旧账号不进 SQLite、旧错误不通知任一窗口、旧页面不导航、关闭旧窗口不取消新请求、新页面仅导航一次。最终宿主增量构建 0 错误；日志 `login-multi-final.log`、`linux-login.log`。补测通知计数时的编译错误已修正，未修改产品错误处理。

相关测试首次 14/15，失败在 Path.GetTempFileName 被当前机器系统 Temp 权限拒绝，尚未进入待测业务（`login-multi-tests.log`）。使用进程内 TEMP/TMP 指向本轮隔离 `test-temp` 后相同二进制/相同筛选 15/15（`login-multi-tests-isolated.log`）；不改 ACL、系统设置或测试断言，finally 恢复环境变量。

性能/生命周期：不新增服务、定时器或锁；全局只保留一个正在进行的登录页面，卸载/被替代/成功/失败均解除。未实测原生认证窗口或长期内存，不声称取消会关闭平台 WebView（现 API 无取消参数）；新页面发起后旧请求不遵守 transport cancellation 的迟到路径已覆盖。用户真实账号未读取或使用。回退仅本提交，无数据迁移。

提交：随 `fix: supersede login attempts across windows` 独立提交；后续补准确哈希。下一步把已建立的离线页面契约接入常规 CI，再完成本轮双平台完整回归。

## 2026-11-07 晚间轮次起点

开始：17:38（Asia/Shanghai），HEAD `42105f00`，分支 `feat/material3expressive-migration`；只有既有未跟踪 `compose/`，本轮不修改。M3E `859a69e5`、AutoSettingsPage `dd3ab795` 及其他 gitlink 与上轮一致。系统 dotnet 仍不解析 10.0.401，使用上轮安装的 `%LOCALAPPDATA%/PixevalMigration/dotnet-10.0.401/dotnet.exe`；不改 global.json。

沿用上轮 Windows/Linux 368/368 的已提交结果，不重复未变代码的全套测试。日期/小数模板、业务取消样本及原生 UI 仍是缺口；P00 实施中、P01 门控不变。证据根目录 `artifacts/m3e/2026-11-07-evening/`。原生宿主 PID 28068 在新隔离目录启动，能读取登录/更新说明 accessibility tree，但两次重新选择窗口后激活均报 `failed to activate captured window`；未操作个人账号或设置，已停止该独立进程。原生输入/缩放/焦点不标为通过。

## P00.05j：扩展日期值的精确时区相等性

状态：已验收（模型契约，非日期编辑 UI）；关联 F03/F23/F24。基线 `42105f00`，依赖/SDK 不变。

发现：`ExtensionSettingsEntry` 的通用 EqualityComparer 对 DateTimeOffset 只比较 UTC 时刻。使用相同瞬间、+05:30 → -03:30 的固定样本，编辑被当成未改变，偏移、回调和保存值均不能更新。`date-contract-before.log` 16 项中该项失败，其余 15 项日期解析用例通过；此前构造测试替身误用属性而非 ABI Get 方法的编译错误已修正，没有改 SDK。

修复：仅 DateTimeOffset 使用 EqualsExact；其他设置类型保持原比较规则。同值不重复回调，偏移变化正常通知，保存仍为 DateTimeOffset，重置保留默认 offset 和 100ns ticks。测试替身只提供固定元数据，不加载原生库、真实账户或网络。

验证：测试 Release 构建 0 错误/201 个既有警告；日期模型、解析、扩展 YAML、嵌套设置和 i18n 合计 31/31（`date-value-fixed-build.log`、`date-value-fixed.log`）。解析/UI 注册属于下一独立步骤，不以这份结果宣称 UI 已验收。此步无视觉变化、无新增任务/事件订阅；未测原生性能。回退只撤本步，不变文件格式或默认值。

提交：`318e4893`（`fix: preserve offset-only edits in extension date settings`）。下一步：真实设置页完整日期编辑、无效输入和浅深主题验证。

## P00.05k：完整日期时间编辑及局部 Material 验证反馈

状态：待验收（实现与 headless 自动验证完成；原生 UI 条件仍缺失）。关联 F03/F23/F24/F26。基线 `318e4893`，依赖 gitlink 无变化。

契约与实现：通过现有设置值工厂注册 DateTimeOffset 编辑器，沿用 Avalonia TextBox 的文本选择/输入/撤销和当前 Material 主题。显示完整 ISO 日期时间，允许 0–7 位小数秒且要求显式 ±HH:mm；不推断本机时区、不截成日期。无效/空/缺时区输入保留原文本和最后有效模型，显示本地化错误文字及读屏帮助。原生扩展 setter 抛错显示在同一错误区域，不静默忽略。DateTimeOffset 同一时刻不同 offset 在 Avalonia 双向绑定处也会被去重（`date-ui.log`），因此控件对解析后的值直接写入现有设置，并在挂载/解绑时管理唯一通知订阅；不修改 SDK、持久化和其他控件模板。

自动证据：`date-before.log` 复现缺少编辑入口；15 例解析/边界/格式拒绝、精确模型回调和浅深主题重绑/退订/重新挂载/错误恢复用例，连同 Material 与 i18n 共 45/45（`date-visible-error-tests.log`）。错误 setter 用例曾失败，修复后通过；期间有一次在编译器已读源文件之后编辑导致输出时间较新而二进制仍旧的增量构建，最终在停止编辑后重新构建核验，没有降低断言。

固定原生宿主 `extensions` 浅深均退出 0：键盘文本输入、Ctrl+Z、offset-only 编辑、无效文本保护、模型更新、保存和原有颜色/YAML 重载全部通过。最终 `date-accepted-build.log` 0 错误/201 个既有警告，`date-accepted.log` 退出 0。已查看浅色错误和深色正常截图：第八个条目可见，错误文字完整显示；图片在 `date-accepted/`。这属于真实页面的 headless 绘制/输入，不是原生窗口验收。

Linux：同 SDK 下日期行为/Material/i18n 45/45、固定宿主退出 0（`linux-date/`）；此结果早于最后加入 Material 可见错误文字，最后视觉反馈的 Linux 覆盖留给本轮最终回归。Windows 最终已包含该反馈。

工具与资源：独立安装 dotnet-t4 3.0.0、XamlStyler 3.2501.8 至忽略的 artifacts/m3e/tooling，不变应用依赖。系统临时目录拒绝 t4 写入，改用本轮独立 temp 后生成成功；Language.cs 为实际 T4 产物，只有生成器 runtime 标头及新常量变动。仅默认 zh-Hans 添加提示；JSON 解析、XAML-Styler、相关 C# 空白格式化及 diff --check 通过。

性能/生命周期：没有新增后台任务；控件脱离页面后不再接收模型通知，替换/清空 DataContext 会解除旧订阅，重新挂载读取最新值。未做长期原生内存或 GPU 基准；既有列表/小说基准未受影响，不重复运行。回退仅本提交，用户数据类型/默认值/文件格式保持。

未覆盖：原生 IME、系统剪贴板、读屏设备、触摸、DPI/窄窗；尚未因此勾选 P00.05k 或解除 P01 门控。日期时间完整编辑器作为专用值控件保留，不计划以日期选择器替换。

提交：`d164f6b2`（`fix: restore complete extension date editing with validation`）。下一步：独立补小数显示/步进契约或列表切源取消样本，不依赖原生验收结论。

## P00.05l：生成小数设置的显示与输入绑定

状态：待验收（实现/自动验证完成，原生完整输入矩阵未覆盖）；关联 F03/F23/F24。基线 `d164f6b2`，依赖不变。

复现：普通 NumberSettingsEntry<double> 的真实 SettingsCard 在浅色 en-US 与深色 fr-FR 分别应显示 1.5 / 1,5，实际都显示 2。`number-before.log` 2/2 失败；不能把 Value 属性仍为 1.5 当成显示正确。

实施：应用现有值工厂为 INumberSettingsEntry<double> 注册薄的 DoubleSettingsValue（原 NumericUpDown），使用 G 格式；Min/Max/Step/Placeholder/双向 Value 继续使用原绑定和 DoubleDecimalConverter，未改解析算法、数值类型、默认值、原生 SDK 或 AutoSettingsPage gitlink。按固定依赖的工厂规则在预设前注册，覆盖普通/扩展小数，整数仍走 F0 预设。只有一份应用小数值模板，无第二套设置模型。

验证：Release 测试构建 0 错误/201 个既有警告。普通生成设置在浅深主题、小数点/逗号下，实际 TextBox 键盘输入 2.75/2,75 → Enter、向上步进到 3、模型设回 0.5 均正确；范围/步进与整数 F0/整数值保持。连同 NestedSettings/Material 共 36/36（`number-fixed.log`）。XAML-Styler、diff --check 通过。宿主增量构建 0 错误/1 个既有警告，`number-host.log` 退出 0，实际原生扩展的 1.25 显示、2.75 编辑、double 字典保存、range/step、重置与日期/颜色/YAML 重载全部通过，浅深截图在 `number-host/`；已查看深色图，Scale 显示 1.25。

性能/生命周期：只改变小数值模板的格式，无新增任务/事件订阅；不重跑列表/小说性能。用户文件格式和回退兼容保持，撤回本提交恢复旧模板即可。未验证 decimal 表示范围外的 double、极端精度、所有无效输入/清空路径、原生 IME/剪贴板/DPI/触摸；不宣称完整 P03 或设置 UI 已验收。Linux 最终同轮回归覆盖，不以 Windows 结果替代。

提交：`87c17443`（`fix: preserve fractional values in generated numeric editors`）。下一步：P00.03/P00.05 列表分页中途取消、切源及共享源资源释放样本。

## P00.05m：分页未交付条目与共享源生命周期

状态：已验收（数据提供器的确定性行为基线；不代表列表原生 UI/性能验收）。关联 F07/F08/F09/F13，基线 `87c17443`，依赖未变。

证据：用不响应取消、可手动完成第二次 MoveNext 的固定枚举器，先创建一个条目但不交付。切源后条目 DisposeCount 为 0，分页失败也泄漏；直接关闭 IncrementalSource 后迟到成功/末页仍返回结果。`provider-before.log` 5 项中 4 项失败，共享源原有语义通过。原 ACCEPTANCE_CASES 把图片 SourceLoadLifetimeTest 当作列表切源证据，现已区分。

实施：IncrementalSource 在每次枚举前后同时检查调用和自身寿命令牌，包含 false/末页分支；页面成功交付前拥有已创建条目，失败/取消/工厂异常则逐一释放。清理异常继续释放其余条目并聚合原始异常，没有吞掉错误。保留原工厂、分页大小、去重、计数、限额、被中断枚举器重试及共享提供器实现。

验证：Release 构建 0 错误/201 个既有警告；7 个新增场景及已有集合、重试、WorkListBox、图片源生命周期合计 35/35（`provider-fixed-build.log`、`provider-fixed.log`）。固定旧响应不写入新源，新源仍可加载；共享视图换源不取消另一持有者，最后关闭才释放源/已交付条目一次；错误回调收到原对象，两个释放异常均保留。无任意计时延迟、外网或个人账户。相关格式化与 diff --check 通过。

生命周期：修复已创建但未显示条目的确定性泄漏；正常分页不新增后台任务，不改变列表容器。未测原生 GPU/工作集，既有性能结果不重复套用。UI 线程接收已完成整页期间的取消窗口另行补测；该项不以本步骤自动通过替代。回退仅本提交，无数据格式变化。

提交：`528b0989`（`fix: release unpublished entries when incremental pages fail`）。下一步：完整页面从源到集合的交付取消及通知重入边界。

## P00.05n：整页结果交付时的取消与关闭重入

状态：已验收（集合交付契约，无视觉改动）。关联 F07/F09/F13，基线 `528b0989`。

基线证据：通过排队 SynchronizationContext，源 Task 已成功完成但 UI 续体未执行时关闭集合，整页两个对象均未释放；实际 SimpleViewDataProvider 在首个 Add 通知内关闭时，仍继续添加第二项。`delivery-before.log` 两项均失败，独立于前一分页内部修复。

实施：在源完成、集合接收和逐项交付边界检查取消，只释放未被提供器接收的部分。已交付对象由原提供器释放，避免双重 Dispose；关闭后的清理异常向等待者传播，不能因 OnError 已解绑而当作正常 0 项结果。抽出内部 IncrementalPageLifetime 供源和集合共用同一异常聚合清理逻辑，无全局行为替换。

验证：新增 UI 排队取消、释放异常、首项通知关闭三例，与前步/集合/重试/WorkListBox/图片源共 38/38（`delivery-fixed.log`）；Release 构建 0 错误/201 个既有警告（`delivery-fixed-build.log`）。正常共享加载与取消单个等待者契约仍通过；模拟两个线程之间的交付不用固定延迟。格式化和 diff --check 通过。

生命周期/性能：取消页所有条目恰好释放一次，列表关闭后不再接收剩余结果；正常交付新增廉价 token 检查，Skip 枚举仅在取消路径创建。未重新测不经过分页的静态列表/小说 headless 基准，不宣称吞吐量、GPU 或原生窗口已验收。任意第三方 CollectionChanged 处理器自行抛错、枚举器 DisposeAsync 抛错的组合仍未覆盖；本步骤不改变这些既有异常语义。

提交：`05ca95b3`（`fix: release canceled pages during collection delivery`）。下一步：搜索补全的迟到请求、页面卸载与键盘提交基线；继续保持 P00/P01 门控。

## P00.05o：搜索补全、Enter 与离页取消

状态：待验收（真实页面的离线 headless 行为完成；原生 IME/指针/系统焦点未覆盖）。关联 F10/F07，基线 `05ca95b3`，Avalonia/M3E/Mako gitlink 均未变。

固定样本：新增 `search` 宿主模式，复用真实 App、SearchPage、AutoCompleteBox、NavigationPage 和假账号持久化路径。全部 Mako 命名 HTTP 客户端由本地 Handler 接管，只响应固定认证/趋势/选项/补全，其余请求记录并拒绝。补全响应手动反序完成且故意忽略 transport cancellation，未发真实登录或 API 请求。内部 App endpoint 不可见导致首次工具编译失败；核对锁定 WebApiClientCore 的实际命名实现后按公开命名配置接管，没有添加反射或改 SDK。

基线缺口：`search-before.log` 复现有选中补全时 Enter 不替换文本；锁定 AutoCompleteBox 的 class handler 在页面 bubbling handler 前消费 Enter。第一轮局部修复后 `search-unload-before.log` 再复现页面卸载未取消请求；随后 `search-plain-before.log` 复现无选中项的 Enter 也未搜索。三份失败证据保留，没有通过只设置模型属性替代键盘路径。

实施：同一个既有 Enter 处理器在 tunnel 阶段处理，保留已处理事件守卫、补全各类别与普通搜索入口，不保留第二套处理入口；其他按键继续交给 AutoCompleteBox。卸载使版本失效、取消/释放 CTS、清空候选；挂载读取保留查询并恢复补全；脱离视觉树的绑定更新不启动请求；排队的指针提交检查页面/版本。没有替换控件或修改一秒 debounce。

验证：最终 `search-final.log` 退出 0，浅深共 10 个交互组：最后关键词、反序响应、方向键选择、Enter 保留前缀/光标且不搜索、四类数字入口、清空、离页取消/迟到无回写/重挂载、普通 Enter 恰好导航一次及已处理 Enter 不重复。所有未知请求列表为空，实际请求清单与截图在 `search-final/`。已查看深色父窗口页面；父窗口截图不包含独立补全 popup，不宣称弹层视觉验收。最终宿主构建 0 错误/201 个既有警告，相关 Material/筛选/快捷键 65/65（`search-related.log`），测试增量构建 0 错误/1 个既有警告。XAML-Styler、相关 C# 格式化、diff --check 通过。

生命周期/风险：输入替换/清空/卸载均取消旧请求并释放 CTS，重新挂载不丢查询；真实网络失败、旧失败通知隔离、指针提交、原生 IME/触摸/焦点仍待补，不能据此勾选整项或解除 P01 门控。无列表/小说布局变化，不重复静态基准。回退只撤本提交，账号数据仅在本次隔离目录。

提交：`72e8f889`（`fix: preserve search completion keyboard and page lifetime contracts`）。下一步：固定补全失败反馈与恢复，然后高级搜索请求参数/权限范围基线。

## P00.05p：搜索补全失败反馈与恢复

状态：待验收（浅深 headless 错误通知/恢复通过；原生通知交互未覆盖）。关联 F10/F04，基线 `72e8f889`。

证据：锁定 Mako 的补全调用在传输异常后记录日志并返回 null，SearchPage 原逻辑随后枚举该值，后台 Task 失败且没有用户反馈。固定 HttpRequestException 下 `search-error-before.log` 失败于当前查询必须显示错误通知，保留旧行为失败记录。

实施：对现有 SDK 的 null 失败结果显示本地化错误，保留输入和即时用户搜索入口；额外解析/派发异常记录 FileLogger 后走相同反馈。错误提示派发时检查加载状态、取消、版本和原查询，旧失败不能打扰当前查询；没有改 Mako 的日志/HTTP 行为。仅 zh-Hans 新增提示，Language.cs 由 T4 生成，不补其他语言。

验证：`search-error-fixed.log` 退出 0，浅深共 12 个交互组，含前步全部契约、当前失败、下一查询恢复、旧请求失败不新增通知。`search-error-fixed-build.log` 0 错误/201 个既有警告；i18n/MaterialWrapper 11/11（`search-error-tests.log`），测试增量构建 0 错误/1 个既有警告。已查看浅色错误图：通知明确可读、原查询与即时搜索候选保留；浅深截图位于 `search-error-fixed/`。JSON 解析、T4、格式化及 diff --check 通过。

生命周期/边界：沿用上一提交的 CTS/版本控制，无新定时器或长期订阅；底层原始传输异常仍在隔离日志中，未以空候选伪装成功。没有原生 IME、通知关闭按钮、系统读屏或慢网长期资源指标；不解除门控。可单独回退，用户配置格式不变。

提交：`b8b8a689`（`fix: report search completion failures without losing input`）。下一步：F11 真实高级搜索参数与非会员长度区间基线。

## P00.05q：高级搜索参数、权限与范围保持

状态：待验收（模型/真实引擎请求及浅深页面纠错通过；原生完整编辑矩阵未覆盖）。关联 F11，基线 `b8b8a689`，依赖未改。

证据：新 `search-options` 模式使用实际表单/Mako 引擎和完全离线 HTTP，验证合法参数后，`search-options-before.log` 明确输出 `form accepted 123..456, engine produced null..null`。非会员表单允许自定义长度，但锁定 SDK 构造引擎时静默删除上下限，不能把返回结果当成用户要求的过滤结果。

实施：仅在表单 TryValidate 中拒绝 SDK 不支持的非会员组合，提供明确允许区间，保持用户值供修改；字数/词数与阅读时间分别对应 SDK 的已有规则，会员任意区间仍通过。未改 Mako、请求序列化、查询默认值或数据格式。新增默认语言提示并通过 T4 生成；不添加非默认翻译。

验证：19 个实际引擎请求覆盖插画全部参数、三单位各五个非会员范围及三个会员自定义范围；未来日期、反向区间、会员排序、禁用字段/原值保持也有断言。实际浅深 SearchPage 的数字键盘编辑、按钮警告、保留输入、纠正后唯一导航通过。`search-options-accepted.log` 9 组，`search-options-shared-fixture.log` 补全 12 组均退出 0；构建 0 错误/201 个既有警告（最终工具增量构建 1 个既有警告）。i18n/数字/嵌套设置 11/11（`search-options-tests.log`）。相关格式化、JSON/T4、diff --check 通过。

视觉校正：第一次实际截图显示长区间说明被通知模板截断；加入 TextLayout.HasCollapsed 断言后较短版本仍失败（`search-options-visible.log`）。最终改为三行紧凑区间，浅深的字数/阅读时间提示均不省略；已查看最终浅色图，全部四个允许区间可读。没有放宽断言或修改公共通知模板。

生命周期/边界：没有新生产任务/订阅；假引擎枚举器与页面 WorkView 释放，认证只写隔离假账号。HTTP 参数正确不证明服务端结果、网络权限或原生输入已验收；特殊保留字符的关键词/工具、所有语言和完整选择器交互仍待补。不解除 P01 门控。

提交：`4d6a9d1b`（`fix: reject unsupported novel search ranges before submission`）。下一步：登录页面关闭/重复提交的固定慢认证与迟到响应基线，再执行本轮双平台回归。

## P00.05r：登录尝试的关闭、重挂载与迟到响应

状态：待验收（真实 Token 页面/HTTP/SQLite 的浅深基线通过；原生 OAuth 未覆盖）。关联 F05，基线 `4d6a9d1b`。

证据：`login-before.log` 复现卸载登录页面后实际认证 HTTP token 未取消。当前 Mako.ValidateTokenAsync/SetTokenAsync/SetCodeAsync 已支持 CancellationToken；锁定 OAuth TokenProvider 将该 token 传给真实认证，无需修改 SDK。原生 WebAuthenticationBroker 的现有 API 没有取消参数，未假定可以关闭其平台窗口。

实施：每次尝试独占原视图模型和 CTS，忙碌时拒绝重复提交；传递 token 到设置/校验接口。卸载取消尝试并释放 UI 忙碌状态，任务 finally 才释放 CTS；旧 finally 不得清空新尝试状态。OAuth 回调取得后也检查取消，过期回调不设置凭据；非取消异常继续记录，只有当前尝试显示通知。保留原登录导航、错误分类、账号格式和后台订阅同步入口。

验证：`login-final.log` 6 组浅深契约，含空输入不请求、忙碌禁用、重复点击不重复认证、卸载令牌取消、旧 HTTP 未返回即重挂载开始新登录、迟到旧账号不写 SQLite/当前用户、旧 finally 不干扰新忙碌状态、新账号刷新令牌持久化和重新选择、唯一 Home 导航、认证失败保留输入/已存账号。固定 handler 故意忽略取消并成功返回旧响应，不依赖真实网络或不确定延迟。宿主构建 0 错误/201 个既有警告；LoginFailure/MaterialTheme/ViewModelDisposal 15/15（`login-tests.log`），增量测试构建 0 错误/1 个既有警告。已查看深色错误截图，原令牌输入与两种登录入口可用；格式化和 diff --check 通过。

生命周期/边界：CTS 在异步操作终结后释放，取消不抛用户错误；旧非取消异常仍入日志但不打扰新的登录界面。没有测试原生 WebView 的打开/关闭、两个独立登录窗口的并发切换或自动 token 刷新竞争；后台 token 的完整账户生命周期仍需后续场景，不将 F05 整体标为完成。无新永久服务/订阅，无真实账号操作。

提交：`3e0a38d6`（`fix: cancel login attempts when their page unloads`）。下一步：本轮完整 Windows/Linux 回归与固定生成设置剩余类型的可执行基线。

## P00.05s：固定扩展的基础值编辑器契约

状态：待验收（浅深 headless 自动验证通过，原生输入仍未覆盖）；关联 F23/F24，基线 `3e0a38d6`。

范围：只扩充现有固定官方 C++ 宿主，不改生产模板或依赖。字符串经真实 TextBox 键盘输入 Unicode/emoji 与 Ctrl+Z；布尔经 Space 切换；整数经 Up 使用原生范围和 Step；枚举选择项写回原始键值而非显示标签，模型重置同步控件。枚举非默认键新增文件保存/第二个原生宿主重载以及默认重置检查，补齐原文件重载模式遗漏的第八类设置。

验证：`primitive-final.log` 退出 0，浅深两轮全部断言通过，同时保留日期/颜色/小数/YAML 等既有断言，图像与类型清单在 `primitive-final/`。Release 宿主最终串行构建 0 错误/1 个既有警告。早先同时构建宿主和全套测试导致共享 obj 的 DLL/PDB 文件锁冲突，失败日志保留 `primitive-build.log`、`windows-final/`；停止并改为串行后，Windows 完整测试 398/398、零跳过（`windows-final-serial/`）。不是产品回归，没有删除文件、屏蔽错误或弱化断言。Linux 同步验证进行中，结果记在本轮交接。

性能/生命周期：无生产修改，无新增长期订阅；宿主窗口 finally 关闭、App 统一释放。枚举弹层指针/读屏、所有原生输入以及字符串集合编辑/页面退订仍未覆盖，不把八项数据保存等同完整 UI 验收。

提交：`2d6c5d73`（`test: verify primitive native extension editors`）。下一步：确认 TokenizingBox 外部集合订阅在离页时的释放契约。

## P00.05t：字符串集合编辑器的外部事件寿命

状态：已验收（确定性对象保留及既有同步契约；非原生输入验收），关联 F03/F23/F24。基线 `2d6c5d73`。

证据：TokenizingBox 直接订阅外部 ObservableCollection。只保留设置集合、丢弃编辑器，经隔离 helper 与最多四轮 GC 后编辑器 WeakReference 仍存活。`token-lifetime-before.log` 2 项中回收用例失败，挂载前更新/换源/脱离后仍持有编辑器/重挂载的既有同步契约通过。

实现：复用工程 WeakEventListener，不引入另一套通知实现；换源/清空时立即 Detach 旧监听器，静态事件回调不捕获编辑器，解除监听回调只捕获集合。保留仍被调用方持有但尚未挂载/暂时脱离的编辑器同步，因此不简单在 Unloaded 停止全部模型更新。没有改 TokenizingBox 模板、输入提交/去重/删除/事件否决、最大数量或持久化格式。

验证：新增回收与同步两例，Windows 完整 400/400、零失败/跳过（`windows-lifetime-final.log`、对应 TRX），包括原 Material 包装控件真实键盘/删除回归；Release 构建 0 错误/201 个既有警告（`token-lifetime-fixed-build.log`）。格式化与 diff --check 通过。Linux 同步回归的最终结果记在本轮交接。

生命周期结论：外部集合不再强持有编辑器；弱监听器在编辑器收集后的下一次源事件自退订，换源会立即退订。没有宣称整个窗口弱引用、原生 GPU/长期进程工作集均通过；这些仍需真实窗口验收。回退只撤本提交，不影响用户文件。

提交：`13232d62`（`fix: avoid retaining token editors through settings collections`）。下一步：收尾 Linux 字体下搜索范围提示截断修正及双平台验证交接。

## P00.05q 补充：Linux 字体下的范围提示完整显示

状态：待验收（两平台浅深 headless 已通过，原生输入仍未覆盖），基线 `13232d62`。

Linux 最终页面验证在 `linux-final-restored/search-options.log` 捕获 `All allowed ranges are visible without ellipsis` 失败，虽然同版 Windows 通过。现有通知内容 MaxHeight=80，较宽的 Linux 回退字体让原区间措辞换为额外一行，发生省略；不能只凭 Windows 截图接受本轮新提示。

修复仅缩短默认 zh-Hans 区间表述：≤ / ≥ 表示开放端，保留全部四个范围并明确可选不限，仍为三行。不改共享通知几何、会员权限或校验范围。实际执行 T4，键不变所以 Language.cs 无新差异；没有手工改生成文件或补其他语言。

验证：Windows `hints-final.log`、Linux `linux-lifetime-final/search-options.log` 均退出 0，浅深两个长度提示的 TextLayout 都无 collapsed 行，9 组契约/19 个实际离线引擎请求通过。已查看最终 Windows 浅色及 Linux 深色截图，完整范围可读。两平台完整 400/400、零跳过包含同版资源，原失败断言原样保留。原生缩放/读屏仍不据此通过。

提交：`6abde27a`（`fix: keep search range hints readable across platforms`）。下一步：本轮最终构建、源文件一致性和仓库状态交接。

## 2026-11-07 晚间轮次交接

时间：17:38:41 开始，19:09:20 完成验证并整理交接，约 90.7 分钟（Asia/Shanghai）。本轮连续执行 P00 行为基线/局部编辑器修复，没有用等待、重复无关测试或扩展到其他工作区填时长。最后两项为已证实的集合对象保留和 Linux 字体截断，完成后不再开启大步骤。

### 本轮提交

| 范围 | 独立提交 |
| --- | --- |
| 日期 offset 精确相等、完整编辑与错误反馈 | `318e4893`、`d164f6b2` |
| 小数真实显示与键盘输入 | `87c17443` |
| 分页构造/交付取消及未交付资源释放 | `528b0989`、`05ca95b3` |
| 搜索 Enter/离页取消、失败反馈 | `72e8f889`、`b8b8a689` |
| 高级搜索范围/权限、Linux 提示完整显示 | `4d6a9d1b`、`6abde27a` |
| 登录尝试取消与旧请求隔离 | `3e0a38d6` |
| 基础原生扩展编辑器验证 | `2d6c5d73` |
| TokenizingBox 外部集合弱事件寿命 | `13232d62` |

以上 12 个功能/验证提交之外，本节与计划状态校正独立文档提交。不推送、不发布；保留原专用控件、业务服务与数据格式，没有依赖升级或 Rust 后端工作。

### 最终验证

- 固定 SDK 10.0.401 / runtime 10.0.12，Windows x64 与 WSL Debian 13 x64。桌面 Debug 最终均 0 错误，Windows 10 / Linux 6 个既有警告：`desktop-lifetime-final.log`、`linux-lifetime-final/desktop-build.log`。
- 测试 Release 最终均 0 错误/201 个既有警告；完整 **各 400/400，零失败、零跳过**，显式提供固定官方原生 DLL/SO，TRX 在 `windows-lifetime-final/`、`linux-lifetime-final/`。之前 398/398 是 TokenizingBox 修复前结果，因新增两个生命周期契约及生产修复才重跑完整回归。
- Windows/Linux 宿主 Release 最终增量构建各 0 错误/1 个既有警告。extensions 浅深契约全部通过，八种设置文件重载、日期/颜色/小数及新增基础编辑器见 `primitive-final/`、`linux-lifetime-final/extensions/`。
- 搜索补全 12 组浅深离线交互：Windows `search-error-fixed/`、Linux `linux-final-restored/search/`；高级搜索 9 组/19 个真实引擎离线请求：Windows `hints-final/`、Linux `linux-lifetime-final/search-options/`；登录 6 组浅深认证/持久化/取消/错误恢复：Windows `login-final/`、Linux `linux-lifetime-final/login/`。没有真实账号或网络副作用。
- 同步到独立 Linux 源码树的本轮 31 个 src/tools 文件均与当前工作区 SHA256 相同（`linux-lifetime-final/source-sha256.txt`）；gitlinks、global.json 和依赖声明未变。截图已按各步骤查看，但 **headless 绘制/输入不代表原生窗口人工验收**。
- 一次同树并行构建 DLL/PDB 锁冲突已改串行；一次 Linux Debug 误用 Release 的还原资产导致 AttachDeveloperTools 缺失，按配置重新还原后通过。失败记录保留，没有更改包版本。跨平台范围提示失败通过实际文本修复消除，未降低断言。未重复未受影响的静态列表/小说性能基准。

### 状态、限制与下一轮

P00 仍为实施中。P00.05j/m/n/t 的模型/资源寿命契约已验收；k/l/o/p/q/r/s 的实现和上述自动验证完成，原生交互未覆盖，保持待验收。日期模板缺失、小数四舍五入、搜索/登录迟到请求等已由本轮证据消除，不再列为未实施；它们的原生输入仍单独跟踪。P01 继续受 P00 门控，未声称完成任何后续视觉阶段。

原生独立窗口两次激活均报 `failed to activate captured window`，已关闭本轮专用宿主；缺 IME/系统剪贴板/鼠标弹层/触摸/读屏设备/DPI 与窄窗的实际验收。OAuth 原生 WebView 没有取消令牌接口，本轮只增加回调取消守卫，未证明原生对话框关闭；多登录窗口与自动刷新竞态仍需固定样本。极端 double 范围/精度、任意集合通知处理器异常、枚举器 DisposeAsync 异常组合、完整扩展导出/失败、真实图片/动画/GPU 长期性能及其他平台/远程 CI 仍未覆盖。

下一轮优先：沿 P00.05 补 TokenizingBox 字符串集合实际 Enter/分隔符/重复/删除及 IME 边界，并建立多窗口登录切换/后台 token 刷新迟到响应样本；不依赖原生窗口能力的下载/评论失败取消样本也可继续。可用原生交互环境时，先按 F05/F10/F23/F24 补齐本轮页面验收，再评估 P01 前置条件。

仓库：当前迁移分支 `feat/material3expressive-migration`；收尾检查没有未提交的实现或测试。初始未跟踪 `compose/` 在后续检查中已不存在；本轮未对该路径读取内容、编辑、移动或删除，也未纳入提交，不推断其外部变动来源。原始证据保留在忽略的 `artifacts/m3e/2026-11-07-evening/`，所有正在运行的本轮验证进程已正常结束。

## 2026-11-07 本轮起点

- 开始：2026-11-07 04:59（Asia/Shanghai）；分支 `feat/material3expressive-migration`，HEAD `289a89ab`。
- 工作区只有未跟踪的 `compose/`；本轮不读取、不修改、不纳入提交。
- M3E 固定在 `859a69e563b2a01fc87a26255ee11c1d89959677`，其余 gitlink 与索引一致，没有升级依赖。
- 已有 Material 命令栏、包装控件、内容布局及字体兼容测试属于局部实现与自动验证，不能据此将 P01–P04 标为已验收。所有后续阶段仍受 P00 的验收门控。
- 工具：未发现 Rider/Visual Studio MCP，使用 .NET CLI、PowerShell 和精确补丁；未发现已安装的 XAML-Styler。本轮开始时没有根级或上级 `AGENTS.md`。
- 正式 SDK 缺失已解决：从 Microsoft .NET 10 发布元数据取得 10.0.401 win-x64 ZIP，校验 SHA512 后解压到 `%LOCALAPPDATA%/PixevalMigration/dotnet-10.0.401`，未改 `global.json` 或系统 SDK。校验值：`24b670ad3d923bfcf47df6c3b034152398b42f6dbc388e10d783aee1cfb5e5817d399fc0ae2a12cfa822a55e61d34830ccb15c50ef6efee437ab874bb7c79430`。
- 本地原始证据目录：`artifacts/m3e/2026-11-07/`（git 忽略；本台账保留可审阅摘要）。

## P00.03a：测试宿主应用数据隔离

状态：已验收（仅本子步骤；P00.03 固定样本与下载隔离未全部验收）。

基线/契约：F01/F23/F24/F25。审计发现 `ExtensionServiceTest` 枚举 `AppInfo.ExtensionsFolder`，`AppInfo` 静态初始化会清理 `TempFolder`；因此全套基线测试之前必须先隔离，不能直接访问真实用户数据。普通启动、Store 路径选择、设置 YAML、数据库格式保持原契约。

实施：增加宿主可在初始化前设置的 `AppContext` 项 `Pixeval.ApplicationDataDirectory`。仅接受绝对路径，无效值抛错，不能静默退回真实目录。未指定时仍用原路径选择。隔离宿主不执行 Store 数据导入。测试程序集通过模块初始化器为每次进程生成独立目录 `bin/<配置>/net10.0/TestResults/ApplicationData/<随机 ID>/`，保留诊断材料且不加载个人扩展。

自动验证（SDK 10.0.401 / Windows x64）：

- 桌面 Debug 构建成功，0 错误、14 个基线警告；日志 `desktop-debug.log`。
- 测试 Debug 构建成功，0 错误、6 个警告；日志 `tests-debug.log`。
- `dotnet src/Pixeval.Tests/bin/Debug/net10.0/Pixeval.Tests.dll --filter 'FullyQualifiedName~ApplicationDataDirectoryTest' --no-ansi --progress off`：5/5 通过；日志 `data-isolation.log`。
- 覆盖未配置回退、空值/相对路径/非字符串拒绝、全部数据子目录归属、真实设置序列化保存/读取。

人工/UI：本步无视觉变化，不宣称实际窗口验收。隔离启动的实际 UI 验收在 P00.04 记录。

生命周期/性能：路径只在 `AppInfo` 初始化时选取；没有新增常驻服务、后台任务或订阅。保留测试目录作为证据；未测 UI 性能。

未覆盖：原生扩展测试没有固定原生宿主时仍应报告 inconclusive，不代表扩展通过；下载目标须在测试/验证宿主显式设为临时目录，应用数据隔离不会改变普通用户的下载默认值。

提交：`a07f8de9`（`test: isolate migration validation from personal application data`）。

回退：仅撤回该提交；未迁移或删除任何用户数据。撤回后不要直接执行会访问 `AppInfo` 的测试。

下一步：P00.01 指定 SDK 完整基线，P00.02 运行时入口盘点，P00.03 固定样本与 P00.05 高风险契约测试。

## P00.01a：校正上游已修复的字体基线

状态：已验收（完整基线汇总另记）。关联 F01/F26。

基线发现：首次 Release 全套测试 330 项，327 通过、2 失败、1 inconclusive。两项失败均假定 `Anita  Semi-squre` 会在 `Typeface.Normalize` 中抛错；当前锁定的 Avalonia 12.1.5 已不再有此问题。使用本机 ILSpy 读取实际解析的 `Avalonia.Base.dll`，`Typeface.Normalize` 调用 `TryReadWord` 跳过连续空白，没有旧的空 token 异常。这是旧测试假设失效，不能为了维持假设重新禁止合法字体名。

实施：保留生产字体筛选实现；将旧断言改为连续空白名称必须保留，增加空设置回退和实际 Material 主题下 CJK fallback 文本渲染验证。没有降低为“只不抛异常”，仍断言字体名称保留、有效布局和可生成渲染帧。

自动验证：Release 构建成功；字体与三个 Material 测试类合计 34/34 通过，`font-tests-build.log` / `font-theme-tests.log`。原失败证据 `tests-release.log` 和 `full-tests/Pixeval.Tests_net10.0_x64.trx` 保留。

人工/UI：本步仅校正测试；实际 UI 字体切换尚未验收。性能/生命周期：没有生产逻辑变化；新增窗口测试在 finally 关闭、渲染帧 using 释放。

未覆盖：没有要求机器安装 Anita 字体；验证的是该字体名称可解析且可回退，不声称特定系统字体可用。

提交：`cd95845d`（`test: align font baseline with Avalonia whitespace normalization`）；可单独 revert，无用户数据变动。

## P00.01：Windows 指定 SDK 自动验证基线与共用入口

状态：已验收（基线建立，不等于 P00 全功能/跨平台验收）。基线代码 `cd95845d`，M3E gitlink 未变。

环境：Windows 11 Pro for Workstations，内核 `10.0.26300`，x64，16 个测试 worker，约 64 GiB 内存；SDK `10.0.401`，运行时 `10.0.12`。桌面 Debug、测试 Debug/Release 均成功。首次 Release 构建 209 个基线警告，其中 195 个 PE1002 未使用本地化资源警告，另外包括 CS3021、CS0693、CS8604、CS8625、CS9113、AVA3001、CA1416 和 4 个 AVLN3001 无公开构造器资源警告；没有以抑制警告完成验收。

最终完整测试：335 项，334 通过、0 失败、1 inconclusive（隔离目录没有原生扩展宿主）。证据 `tests-release-direct-corrected.log` / `full-tests-corrected/Pixeval.Tests_net10.0_x64.trx`。基线字体失败已在上个独立提交处理。

重要解析版本（源项目的 PackageId 不能误读为已切换到 NuGet）：

| 依赖 | 版本 / 来源 |
| --- | --- |
| Avalonia / Fluent / Headless | 12.1.5 / NuGet |
| AvaloniaEdit / WebView | 12.0.0 / 12.1.0 |
| M3E | 0.0.6 项目标识，实际为 gitlink `859a69e5` 源项目 |
| ComposeAnimation / Shadow / MaterialShapes | 0.3.1-alpha / 0.0.2 / 0.1.3-alpha，均为源项目 |
| MaterialColorUtilities | 0.4.0-alpha / NuGet |
| MaterialSymbols / Rounded | 0.1.2-alpha / NuGet |
| SmoothScroll / Interaction | 12.0.0.1 / NuGet |
| SkiaSharp | 4.154.0 |
| TabView.Avalonia | 1.0.0 |
| MSTest.Sdk | 4.4.1 |

实施：`scripts/verify-m3e.ps1` 验证锁定 SDK，顺序构建桌面 Debug 与测试 Release，直接执行 MTP，保存 git/submodule/SDK/解析依赖/TRX/日志；证据目录必须为空，避免覆盖旧记录。CI 改为 Windows/Linux 矩阵使用同一脚本，并上传证据。Windows 上用 `-SkipBuild` 验证脚本的证据生成和测试调用，334 通过、1 跳过；目录 `script-validation/`。CI 尚未推送/运行，不能称远端矩阵通过。

工具限制：`dotnet test --project ... --configuration Release --no-build` 在当前 Windows 自动化宿主的 MTP named-pipe 连接处抛 `UnauthorizedAccessException`，0 测试执行；日志 `tests-release-corrected.log`。直接执行相同测试 DLL 正常，不改测试断言或降低权限要求。后续统一用脚本/直接 MTP 入口。

人工/UI 与性能：此提交无视觉变化，实际 UI 与性能留给 P00.04；全套测试耗时约 12 秒，只是测试运行耗时，不是应用性能预算。

未覆盖：原生扩展宿主、Linux/macOS/移动端/Browser 实际运行、发布裁剪/AOT 和完整人工矩阵。WSL Debian 13 可用但未预装 .NET / PowerShell，将继续尝试独立 Linux 基线。

提交：`3863e404`（`build: add reproducible Windows and Linux migration validation`）；回退仅脚本/CI/台账，无依赖版本和用户数据变化。

## P00.02a：运行时清单、操作用例及隔离验证宿主

状态：已验收（清单/宿主本身；P00.02 的完整固定扩展入口及所有真实操作仍待执行）。关联 F01–F27。

实施：新增仅开发时使用的 `tools/Pixeval.MigrationValidation`。`inventory` 通过真实 App 初始化与 `SettingsPageViewModel.LocalGroups` / `NavigationPageRegistry` 导出元数据，禁止读取设置 Value。`ui` 使用真实 App 生命周期和外壳；两模式均要求新建证据目录，在 App 初始化之前隔离数据，下载宏也写入该目录。没有修改产品导航、设置注册或用户数据格式，没有复制业务控件。

自动验证：SDK 10.0.401 Release 宿主构建成功（205 个既有依赖/本地化警告，0 错误）；`inventory` 退出 0。导出 22 个导航定义、33 个页面、6 个主设置组、76 个设置节点（61 个叶节点）、19 类首页来源；快照提交在 `BASELINE_INVENTORY.json`。检查键唯一性和每种首页来源均有映射。证据 `validation-host-build.log` / `inventory.log` / `inventory/inventory.json`。

校正：小说设置在阅读器私有侧栏，主设置模型没有 Novel 组；自动下载更新字段标为未使用，未注册编辑入口；History/WatchLater/Download 注册为需要登录，保持原样。`ACCEPTANCE_CASES.md` 覆盖 27 类功能的具体操作/负向条件、动态页面参数、已知快捷键、非主设置入口及自动证据和人工缺口；不是通过报告。

实际 UI 尝试：隔离宿主打开真实 Windows 窗口，UI Automation 观察到未登录导航禁用、Settings/Extensions 可用、刷新令牌输入和 WebView 按钮、首次更新说明与确认按钮。未输入任何凭据。隐藏启动与正常窗口启动各尝试一次，截图均只有桌面背景，`sky.activate_window` 均返回 `failed to activate captured window`；重新枚举窗口后仍无法激活。停止本轮创建的两个独立进程，没有触碰其他应用。**鼠标/键盘、真实浅深主题、窗口关闭保存/焦点与截图验收全部未通过，不用 accessibility tree 冒充交互证据。**

生命周期/性能：inventory 结束调用真实 AppViewModel.DisposeAsync；没有新增产品常驻服务。原生验证进程因工具阻塞而终止，不能据此判断正常退出生命周期。未采样性能。

未覆盖：固定原生扩展、已登录业务页面、实际 IME/触摸/DPI、窗口交互与性能；P00/P01 的门控继续保留。后续选择不依赖此窗口验收的 P00.03 固定样本和 P00.05 异步行为。

提交：`f3ba3701`（`test: export runtime migration inventory from an isolated host`）。回退删除验证工具/清单/记录即可，不影响产品数据。

## P00.04a：Linux 构建与完整测试基线

状态：已验收（自动基线）；P00.04 的原生交互/截图/性能仍待验收。代码基线 `3863e404`；与 Windows 的生产代码/测试相同，尚不含后续验证宿主工具。

环境：WSL2 Debian 13，Linux `6.6.87.2-microsoft-standard-WSL2`，x64；Microsoft 官方 Linux SDK 10.0.401 / runtime 10.0.12。SDK SHA512：`51c8b999af9e8dd9998c9edc5944e19a90788862068acd38694e098889054ce8c23d4f0c5cccfa16bf187d044562359e5ee69a9f8ad0bbe913ba90311fbce25b`。

隔离方式：用 `git ls-files --recurse-submodules` 枚举 3329 个受版本控制文件，归档后在 `/home/summpot/.cache/pixeval-m3e-20261107/source` 构建；未复制 `compose/`、Windows bin/obj、个人设置或账户。SDK 和输出也在该专用缓存目录，没有改用户的其他源码工作区。

结果：测试 Release 构建 0 错误、209 个同类基线警告；完整测试 335 项，334 通过、0 失败、1 个固定原生扩展宿主缺失跳过；桌面 Debug 构建 0 错误、14 个同类基线警告。未修改测试来适应 Linux。日志与 TRX 已复制到 Windows 证据目录 `artifacts/m3e/2026-11-07/linux/`；测试耗时 13.3 秒，不代表 UI 性能。

平台矩阵：

| 平台 | 构建/自动测试 | 实际交互/发布 |
| --- | --- | --- |
| Windows x64 | 桌面 Debug、测试 Debug/Release、完整测试通过（原生扩展样本跳过） | 隔离窗口启动，激活/截图失败；IME、触摸、多屏 DPI、焦点和正常退出未验收；裁剪/AOT/安装器未运行 |
| Debian 13 / WSL2 x64 | 桌面 Debug、测试 Release、完整测试通过（同一跳过） | 没有 Linux 桌面输入验收；WSLg 不等价于 Linux 发布环境 |
| macOS | 未执行，缺对应宿主 | 文件选择/剪贴板/窗口/Cmd 修饰键和发布未验收 |
| Android / iOS | 未安装对应工作负载，未执行 | 安全区、返回键、触摸、文件选择、生命周期未验收 |
| Browser | 未执行 wasm 构建/运行 | 保持项目实验状态；不能声称新平台支持 |

回退/生命周期：只新增证据记录，无生产改动。独立 Linux 缓存/测试文件保留用于复现；不进行用户目录清理。

提交：`3306e602`（`docs: record pinned SDK Linux migration baseline`）。下一步 P00.05 对话框异步错误和取消契约，不进入依赖原生 UI 验收的 P01 资源迁移。

## P00.05a：修正异步 headless 测试的等待边界

状态：已验收。关联 F04/F07/F21；仅测试基础设施与调用点，没有生产逻辑修改。

发现：新建对话框错误测试在明显应超时的代码上瞬间“通过”。核对实际 Avalonia.Headless 12.1.5 API 和编译后的测试 IL，`Dispatch` 没有 `Func<Task>` 重载，`Dispatch(async () => ...)` 选择同步泛型重载 `TResult=Task`，只等待外层 `Task<Task>`。这导致 `await` 之后的断言可能没有交回测试框架。不能将这个结果用作行为等价证据。

实施：增加 `DispatchAsync`，显式调用 `Dispatch<bool>(Func<Task<bool>>)`，让 UI dispatcher 存活到整个异步委托完成。修正全部既有异步调用点：对话框（浅/深两例）、Material 列表滚动回收、动画迟到 preview。新增用例在 `Task.Yield` 后故意触发断言失败并由外层断言捕获，证明失败能传回框架且续体仍在 UI 线程。

验证：SDK 10.0.401 Release 构建成功；`HeadlessTestSessionTest|MaterialThemeIntegrationTest|UpdatableAnimatedBitmapTest` 合计 24/24 通过（6.93 秒）。日志 `async-dispatch-build.log` / `async-dispatch-tests.log`。没有删除、放宽现有生产行为断言。

台账校正：之前 Windows/Linux 的 335 项运行总数是实际框架报告，但其中上述 4 个异步用例的后半段证据不可靠；Windows 已由本步重新验证，Linux 待同步该修正后重跑相关类。之前新对话框 6/6 的 `dialog-failure-before.log` 也无效，不计验收，使用修正后的测试结果另行处理。

人工/性能/生命周期：没有原生交互变化；测试 session 现在在异步验证结束后才释放，不再遗留未完成的 UI 测试续体。没有应用性能结论。

提交：`8256f094`（`test: await complete headless UI operations and assertions`）。回退会重新失去异步断言证据，不建议在后续迁移中绕开此入口。

## P00.05b：对话框异常后的重试与释放

状态：已验收（自动行为，未替换控件或视觉）；关联 F04/F21。原生焦点/键盘仍未验收。

契约：按钮和 Closing 事件抛异常必须传回 HideAsync 调用方，当前 Show 保持待完成且可以重试；Closed 抛异常必须传回 ShowAsync，但不能使实例永久处于“已显示”。deferral 等待期间重复请求只处理一次，Cancel 阻止完成后允许重试。

证据：修正异步测试边界后，原实现 6 项中 5 项失败（4 个重试超时、1 个复用时 already shown），1 个取消 deferral 通过。日志 `dialog-failure-reliable-before.log`；之前错误等待方式的绿色结果作废。

实施：RequestCloseAsync 在 finally 中仅为同一未完成显示请求释放关闭门闩；成功请求仍由 CompleteClose 清理。CompleteClose 在通知 Closed 之前清理内部引用和门闩。没有 catch/吞异常，没有改变结果枚举、按钮入口、deferral 等待或 Closing.Cancel。

验证：Release 构建 0 错误、205 个既有警告；新回归 6 项加 Material 集成 10 项，16/16 通过。证据 `dialog-failure-build.log` / `dialog-failure-after.log`。取消令牌和宿主退出仍需单独确认，不据本步声称全部对话框契约通过。

生命周期/性能：异常不再遗留不可重试的关闭状态；关闭后清除 host/TCS 引用，即使 Closed 失败也可重用。无视觉或长期对象新增，无性能结论。

提交：`aed2fb1a`（`fix: recover dialog lifecycle after event handler failures`）。回退仅对话框此处逻辑、对应测试和记录。

## P00.05c：对话框既有取消、嵌套和键盘契约

状态：已验收（headless 自动输入）；关联 F04/F21。没有生产代码变更。

固定的既有行为：预先取消/显示后取消令牌均以 None 完成并触发 Closing/Closed；Closing.Cancel 仍能否决令牌取消，随后显式关闭可以重试。重复 Show 抛异常且不破坏首个显示。嵌套只允许顶层命中，关闭顶层恢复前一层命中和焦点。无修饰 Enter 执行可用默认按钮，Escape 执行可用 Close；Ctrl+Enter 和无 Close 按钮时 Escape 不关闭。

验证：Release 构建成功；新增 8/8 通过，包含实际 Avalonia headless KeyPress/KeyRelease 与焦点管理器检查。日志 `dialog-contract-build-fixed.log` / `dialog-contract-first.log`。未把 Closing 对令牌的否决行为改为强制取消，避免迁移过程中改变既有契约。

未覆盖：宿主关闭/重新安装时的未完成显示、取消与 deferral 竞态、已关闭显示遗留的取消回调、关闭最后一个对话框后的外部焦点、原生 IME/Tab/屏幕阅读器。后续逐项处理，不因当前 8 项通过将 P04 标记完成。

生命周期/性能：测试在 finally 关闭自己创建的窗口，在 session 完整结束后释放；无产品生命周期变化或性能判断。

提交：`ba19f94b`（`test: preserve dialog cancellation nesting and keyboard contracts`）。

## P00.04b：真实页面的隔离渲染快照

状态：已验收（捕获工具和有限样本）；P00.04 的原生交互及性能继续未验收。关联 F01/F03/F21/F22/F24/F26。

实施：验证宿主新增 `capture` 模式，在真实 App 初始化和主题下使用 Skia headless 绘制。页面装入现有 NavigationPage，使标题和附加命令栏保持可见。覆盖设置主页、6 个真实设置组、导航编辑器、帮助、空扩展列表和空登录页；1000×720、zh-Hans、Light/Dark，首屏/部分末尾/启用 expander 展开首屏合计 42 张。不会编辑设置或触发维护/登录命令。模式说明见 [VALIDATION_HOST.md](VALIDATION_HOST.md)。

验证：Release 构建 0 错误；模式运行退出 0，42 张 PNG 非空、尺寸正确、布局边界有限，保存 SHA256/视觉控件数。证据 `capture-settled-build.log` / `capture-settled.log` / `capture-settled/captures.json`。抽查设置卡片、浅深导航编辑器及操作栏、帮助 Markdown、字体展开内容等图像，中文可见、命令栏可见；没有逐张签署完整视觉验收。

迭代证据：`capture-first/` 直接承载 Page 缺少命令栏，不作为最终快照；`capture-navigation/` 补容器但尚无动画稳定窗口；最终使用 `capture-settled/`。图像只存 ignored artifacts，不将大量二进制加入源码。

生命周期/性能：每页在 finally 脱离内容并关闭窗口，真实 AppViewModel 在 UI session 完成前 DisposeAsync；显式使用异步 Dispatch<bool> 等待完整操作。捕获等待真实动画 500 ms 后再布局和绘制；累计时间包含等待/编码/磁盘写入，明确不是性能基线。

未覆盖：完整外壳/标签、登录态业务页、所有嵌套条目、扩展、原生 DPI/触摸/IME/焦点、全部动画终态及绑定日志审查。深色为窗口局部主题，配置值仍为默认浅色。P01 门控未解除。

提交：`53d7623f`（`test: capture isolated migration pages with real navigation chrome`）。

## P00.05d：宿主退出、未完成 deferral 与旧回调

状态：已验收（headless 生命周期）；关联 F04/F21，仍保留原生退出验收缺口。

发现：宿主窗口关闭没有通知对话框的待完成任务。3 个回归全部超时：嵌套显示、按钮 deferral、Closing deferral；证据 `dialog-host-before.log`。关闭后的旧窗口还可通过 AdornedElement 附加引用保留。

实施：订阅 TopLevel.Closed，宿主消失时以 None 完成所有显示，解除事件/adorner 与窗口引用。已失去 UI 的操作不继续等待用户否决或 deferral；存活宿主的令牌取消仍经过原 Closing.Cancel。按钮/Closing 的等待同时观察当前显示完成，旧 deferral 后续完成不会进入下一次显示。取消回调捕获其所属显示任务，完成后不再对可复用实例发送关闭。等待胜出的任务仍正常传播异常。

验证：新退出/迟到用例由 3/3 失败变为通过，另加“Closed 中复用实例后旧取消回调无效”的竞态用例。Release 构建成功；全部 ContentDialog 三类加 Material 集成共 28/28 通过，见 `dialog-host-final-build.log` / `dialog-host-final.log`。保留结果、正常 deferral、取消/否决、键盘和嵌套焦点用例。

生命周期/性能：所有 Show 的 finally 仍负责面板移除/Closed 通知，窗口关闭事件不直接重入集合清理；RunContinuationsAsynchronously 保持不变。测试断言宿主列表清空、IsOpen=false、AdornedElement=null，并在新窗口复用同一实例验证迟到隔离。没有使用长期双实现或新常驻任务。

未覆盖：原生窗口关闭保存、外部焦点恢复、重新安装正在显示的 host、令牌取消事件处理器抛错的传播路径。此步不宣称这些路径已通过。

提交：`7272fe5e`（`fix: release modal operations when their host window closes`）。

补充平台验证：把截至 `7272fe5e` 的 19 个已提交文件覆盖到独立 WSL 源码树，Linux Release 构建 0 错误/201 个既有警告，完整 354 项：353 通过、1 个原生扩展样本缺失跳过；桌面 Debug 0 错误/1 个增量构建警告。证据 `linux-dialog/`。已重新执行 P00.05a 修复的异步用例，早期 Linux 4 项等待边界缺口至此补齐；不包含后续新输入测试。

## P00.04c：列表、长小说与关闭后回收基线

状态：已验收（固定 headless 样本）；关联 F07/F13/F18。完整图片/动画、原生 GPU/手势预算仍未验收。

实施：验证宿主增加 `benchmark` 模式；真实 WorkListBox / VirtualizingWrapPanel 文本卡片 1,000 和 10,000 项，真实 NovelMarkdownBox 500 段/40,890 字符。浅深主题各 5 轮，总计 30 轮；每轮 11 个首尾往返滚动位置。记录首帧、滚动逐帧、托管分配、实现化容器、模板构造与即时/整组结束的弱引用。源码不引用测试程序集，不加载网络图片，不更换业务面板。

环境：Windows x64 10.0.26300、16 逻辑处理器、约 64 GB RAM；SDK 10.0.401/runtime 10.0.12；Release、1000×720、真实 Skia headless CPU 绘制和帧读回。初次 `benchmark-first/` 与构建重叠，仅作工具调试；最终 `benchmark-isolated/` 运行期间没有同时执行构建或测试，2026-11-07 05:45 完成。原始 JSON 提交在 [PERFORMANCE_BASELINE.json](PERFORMANCE_BASELINE.json)。

| 样本 | 主题 | 第一轮首帧 ms | 后四轮首帧中位 ms | 后四轮滚动中位 ms | 峰值视觉项 / 模板 |
| --- | --- | ---: | ---: | ---: | ---: |
| 1,000 文本卡片 | Light | 889.26 | 332.20 | 15.58 | 42 / 42 |
| 10,000 文本卡片 | Light | 1341.26 | 930.81 | 7.34 | 42 / 42 |
| 1,000 文本卡片 | Dark | 76.56 | 88.86 | 7.66 | 42 / 42 |
| 10,000 文本卡片 | Dark | 802.07 | 889.09 | 6.70 | 42 / 42 |
| 500 段小说 | Light | 1212.33 | 942.21 | 3.14 | 1016 控件 / — |
| 500 段小说 | Dark | 739.93 | 881.16 | 3.28 | 1016 控件 / — |

解释：Light 最先执行，包含进程缓存/JIT 逐步预热；不能把浅深差异归因于主题本身。计时包括 CPU 帧读回，不能换算为真实 GPU FPS。1 万项文本卡片每轮托管分配约 372 MiB、小说约 233 MiB；虚拟容器保持 42，但数据规模仍影响首屏和分配，这些是后续迁移需要对照的已有成本，没有顺手进行性能重构。

验证/生命周期：30 轮全部完成；首尾目标确实进入视口，回收卡片绑定正确，清空 ItemsSource 后每个已建卡片 DataContext 为 null。窗口关闭后的即时 GC 仍能看到部分列表对象，推进剩余渲染工作并在全组结束收集后，30 个窗口及其内容弱引用全部失效；最终托管存量约 4.58 MiB。不能据此推导 GPU/所有原生资源已无泄漏。

证据：`benchmark-final-build.log`（0 错误/1 个既有增量警告）、`benchmark-isolated.log`、原始 JSON 和 6 张代表 PNG；已查看万项列表与长小说图像，文本/emoji/行内样式可见。复现和比较规则见 VALIDATION_HOST.md：同条件中位数恶化 >10% 触发调查，不设置跨设备硬阈值。

提交：`c523cba1`（`test: establish bounded list and long novel rendering baselines`）。未改生产逻辑，没有新增依赖。

## P00.05e：筛选输入、补全与诊断选区

状态：已验收（headless 输入）；关联 F04/F06/F07。保留 AutoCompleteBox 与原补全实现。

确认的契约：没有选中补全时 Enter 一次提交原文本和光标；有补全时先替换指定区间、保留前后文字并关闭弹层，下一次 Enter 才提交；hint-only 不改文本也不搜索；Tab 从无选中项开始依次选择并循环，不修改文本；移除分析器清空旧建议；已处理 Enter 不重复提交。诊断范围需截断到有效边界、选中指定文字，并能清空选区。

发现/修复：现有 HighlightDiagnostic 在设置 SelectionStart/End 后写 CaretIndex；Avalonia 的光标更新会折叠选区。测试正确初始化语言、弹层和真实 Tab 选择后，6 项通过、诊断选区 1 项失败（预期 0..3，实际 3..3），证据 `filter-input-contract-before.log`。生产代码仅将 CaretIndex 移到设置选区之前，保留焦点/边界规则和所有补全逻辑。

测试隔离校正：独立运行相关测试发现 WorkFilterNodeTest 的静态字段早于语言注册构造 WorkFilterLanguage，依赖其他测试先运行。为该类显式注册资源，并在测试方法内首次取得语言；没有修改过滤语言或降低断言。初次 UI fixture 未注册语言，以及直接设置 SelectedItem 不会同步下拉选择器的测试假设，均单独修正，不把这些错误归咎产品。

验证：Release 构建成功；WorkFilterInputTest、FilterLanguageTest、WorkFilterNodeTest、KeyboardShortcutTest 合计 37/37，通过 `filter-input-final-build.log` / `filter-input-final.log`。没有修改 XAML 或国际化资源。

未覆盖：原生 IME 组合文本、鼠标补全、屏幕阅读器和触摸焦点；不把 headless TextBox/键盘事件等同平台输入法验收。

提交：`d68cfdcb`（`fix: preserve filter diagnostic selection and input contracts`）。

原生通道补查：使用 cua_repl 绑定第三个独立验证窗口（`ui-cua/`），可读取完整登录/更新说明 accessibility tree；点击确认返回 `coordinate input geometry is unavailable`，截图仍只有桌面背景，窗口暴露的 Raise 操作返回 `failed to activate captured window`。已停止仅本轮创建的独立进程。证据强化了工具通道阻塞；未输入凭据、未操作个人设置，原生验收继续未通过。

## P00.05f：导航编辑器的真实页面命令和文件保护

状态：已验收（隔离 headless 页面/文件行为）；关联 F03/F22/F23。没有修改产品页面或 YAML 格式。

实施：验证宿主 `navigation` 模式在单独进程中初始化真实 App、NavigationSettingsPage、NavigationPage、AvaloniaEdit 和命令栏，避免测试通过反射伪造全局 App 服务。通过路由 Click 与平台命令修饰键 + S 执行实际页面入口，保留界面可见/可用状态检查。

契约/证据：浅深各 5 组，10/10 通过：格式化保留解析语义且不应用；保存快捷键使内存与隔离文件一致；无效 `header: [` 保留编辑内容、显示诊断、禁用应用，Ctrl+S 不改变有效文件的任何字节；重置只改待编辑文本；插入文件夹保留资源引用与光标位置，等待显式应用。`navigation-host-build.log` 0 错误，`navigation-contracts.log` 退出 0；通过清单、两张无效状态截图和实际 YAML 位于 `navigation-contracts/`。

人工/生命周期/性能：已查看深色无效 YAML 截图，诊断和禁用命令可见；不是原生操作验收。每个窗口 finally 脱离内容并关闭，App 服务在 session 结束前释放。没有性能比较或完整标签栏/快捷键平台结论。

未覆盖：原生剪贴板复制页面定义、macOS Cmd、输入法、多窗口同时编辑、文件系统写入失败提示和重启后的外壳导航重建。

提交：`fdd6a7a2`（`test: verify navigation editor commands and invalid data protection`）。

## P00.03b：固定官方原生扩展样本

状态：样本构建与 ABI/数据烟测已验收；F24 整体、设置 UI 和卸载生命周期没有因此自动通过。

来源：Common 5.0.0 的 NuGet 元数据指定 `Pixeval/Pixeval.Extensions@20c900a76cb427ad1dac38ed3f64463be2fd496b`。只编译该提交现有 C++ demo，不修改 SDK、应用依赖或 Rust 工作区。新增构建脚本输出源码提交、工具链日志、库路径和 SHA256；测试脚本通过显式参数复制可信单个库到独立数据目录，绝不读取个人扩展。

构建：Windows CMake / VS 18 2026 / MSVC 19.52，官方 net8 IDL 生成器通过临时 Major roll-forward 在固定 SDK/runtime 10.0.401/10.0.12 上运行；脚本实际构建成功，见 `fixture-script-verified/`。WSL Debian 安装 Git/CMake/G++/Make 后，同一源码成功构建 `.so`（工具包安装日志 `/tmp/pixeval-m3e-*-apt.log`，构建日志在独立 Linux 源码树同级）。未修改系统 Windows SDK 选择或应用锁定版本。

契约：真实 App `extensions` 模式加载 1 个宿主、15 个扩展、8 个设置，验证 SDK ABI、2778 字节图标、Unicode 文本转换、完整字节流复制、禁用/启用、设置保存与 native 默认值重置。浅深各捕获扩展页/设置页。证据 `native-contracts/`、`native-contracts-final/`；宿主正常退出不等于 GC/卸载通过。

发现：设置页只显示 6/8 个条目。`uint` 颜色没有注册 IColorSettingsEntry/value template，DateTimeOffset 与现有 DateTime 模板不匹配；double 通用模板使用 F0，1.5 显示为 2。没有把缺失项标记通过，也没有为了截图改写数据或临时隐藏条目。下一步需要为这些类型确认完整编辑/精度/时区契约后再修复。

完整测试揭示的阻塞：修复卸载前 Linux 361/361 通过（`linux-native-final/`），Windows 运行约 235 项后发生 AccessViolation，调用栈为 ComObject.Finalize → Marshal.Release（`windows-native-final/`）。既有无样本跳过掩盖了 DLL 先释放、COM 包装器后终结的问题。该生命周期缺陷单独在 P00.05g 修复和验证，不能把 Linux 通过外推到 Windows。

性能/未覆盖：未做原生扩展耗时预算；安装压缩包、优先级/重启、下载器/格式输出、异步失败/取消、原生 UI 仍未验收。构建脚本未远程 CI 执行；本地 Linux 使用同等 Bash 命令而非 PowerShell，脚本 Linux 宿主路径由 CI 后续验证。

提交：`5394d441`（`test: add pinned native extension migration fixtures`）。

## P00.05g：原生扩展卸载与包装器终结顺序

状态：固定原生宿主卸载/回收已验收；不是全部第三方扩展或所有失败回调的生命周期保证。

证据：P00.03b 首次注入真实 DLL 后 Windows 完整测试在 COM finalizer 处访问已卸载库崩溃，Linux 同版没有崩溃。确认 ExtensionsHostModel.Dispose 立即 NativeLibrary.Free，但 Host/Extensions 的 COM 包装器仍存活，之后才 Release。

实施：由 ConditionalWeakTable 将同一 SafeHandle 绑定到真实宿主及每个扩展包装器，不永久强持有包装器；Dispose 清空模型的 Host/Extensions/Handle 引用，剩余消费者继续持有的接口仍保留库。无包装器的加载失败立即释放，有包装器的初始化/SDK/接口转换失败也遵守同一寿命。入口原始引用在 finally 释放。没有强制 GC、后台轮询、永久 pin 或第二套扩展加载实现。

顺序依据：[.NET 10 SafeHandle 文档](https://learn.microsoft.com/en-us/dotnet/api/system.runtime.interopservices.safehandle?view=net-10.0) 说明同次收集的普通终结器先于 critical finalizer；COM 包装器正常终结后，SafeHandle 才调用 NativeLibrary.Free。

验证：新增 NativeExtensionLifetimeTest，卸载时仍持有一个原生接口并执行 GC 后再次调用；随后释放引用，最多 4 轮收集断言宿主/句柄弱引用失效，并实际删除 Windows DLL。验证服务移除宿主/设置组、Dispose 幂等以及已释放模型访问 Host 抛 ObjectDisposedException。相关 2/2 通过，Windows/Linux 完整各 362/362、0 跳过（`native-lifetime-tests.log`、`windows-native-fixed/`、`linux-native-fixed/`）。原生测试继续使用单独应用数据目录。

CI：构建固定官方 demo 后把清单中的库传给验证脚本，上传提交/哈希/构建/测试证据。配置已提交但没有推送或执行远程工作流；Windows 本机脚本与 Linux 同等命令分别运行，Linux PowerShell 脚本路径仍待 CI 实际运行。

最终检查补充：入口包装器在接口类型转换前即登记寿命，原始 ppv 由 finally 释放。桌面 Debug 0 错误/10 个既有警告。一次本轮并行构建宿主和测试争用了同一个 Release 输出，出现 CS2012 文件锁（`windows-lifetime-complete/`）；改为串行构建，不调整代码/测试来绕过构建失败，最终结果见 `native-lifetime-serial-build.log`、`windows-lifetime-serial/`。

未覆盖：恶意或 ABI 违约的扩展、OnExtensionUnloaded 抛错、跨库返回对象、原生错误对象/异步后台线程的所有寿命、扩展多次热重载压力。没有声称这些路径安全或已验收。设置模板缺口不依赖此修复，后续独立处理。

提交：`bfdd51d5`（`fix: retain native libraries through extension wrapper finalization`）。

## P00.05h：扩展颜色条目的模板契约

状态：颜色条目和数据绑定已验收（固定 headless）；原生颜色弹层/键盘/触摸未验收。

修复：新增薄的 ExtensionColorSettingsEntry 类型，仅声明已有 IColorSettingsEntry 契约，使现有 AutoSettingsPage ColorPicker 模板匹配。仍继承原 uint 设置、ValueChanged/ValueSaving/ValueReset，不改序列化、ABI、资源、主题或第三方子模块。

验证：先在真实设置页查找颜色控件，旧实现失败 `Sequence contains no elements`（`native-color-before.log`）；修复后 Windows 与 Linux 浅深均通过，见 `native-color-fixed/`、`linux-color/`。检查 native 默认 ARGB、控件→模型、模型→控件、半透明 `0x80224466`、持久化字典仍为 uint；窗口 finally 释放，复用同一组模型。Windows Release 构建 0 错误/205 个既有警告。已查看深色截图，第七个设置条目出现。

自动化：CI 追加串行构建验证宿主与 extensions 页面契约，归档 PNG/报告，不上传隔离设置和账号文件。远程 CI 未运行；两平台已用本地相同模式验收。没有把 DateTimeOffset 缺失和 double F0 格式列为通过，也未用永久分叉的设置编辑器绕过子模块问题。

未覆盖/下一步：颜色弹层的原生交互与色块预览；日期需要保留时区和时间分量，小数格式需要同时覆盖扩展与普通生成设置。后者实现位于 AutoSettingsPage 子模块，需独立依赖变更或有充分行为证据的局部方案，不能顺手改 gitlink。

提交：`aff89292`（`fix: restore native extension color settings binding`）。

## P00.05i：扩展设置经过 YAML/宿主重载后的类型恢复

状态：已验收（现有文件格式与固定原生宿主重载）；原生 UI 另行验收。

发现：进程内 ValueSaving 成功不足以证明重启保持。固定样本先保存非默认值、调用 AppInfo.LoadAppSettings、再创建第二个真实 ExtensionService，旧实现在整数 7 恢复成默认 3 处失败（`native-reload-before.log`）。记录实际 CLR 类型：整数/枚举/颜色读为 Int64，日期读为 String，字符串数组读为 List<object>；旧 TryGetTargetOrAddDefault 只检查 `value is T`，因此默默用默认值替换。独立 YAML round-trip 用例初次 5 项中 4 项失败，见 `extension-persistence-before.log`。

修复：仅在扩展字典读取边界，将写入器产生的表示按声明类型无损恢复。Int64→int/uint 检查范围，Int64→double 检查精确往返及 2^63 上界，DateTimeOffset 按 invariant O 格式保留时间/ticks/offset，字符串集合要求所有元素都是 string。已经匹配的类型仍直接返回；TryGetTarget 的失败读取不改字典。未改 YAML schema、文件位置、Native ABI、默认值、普通设置迁移或用户数据清理策略。

验证：6 个专门用例覆盖 ARGB 全位、日期/ticks/非整小时时区、Unicode/空字符串/顺序、整数与整数形式的 double，以及负数/溢出/小数转整数/超过 double 精度/混合集合拒绝；连同 LegacyAppSettingsMigrationTest 合计 8/8。Release 构建 0 错误/201 个既有警告。真实宿主进一步比较 7 类数据在磁盘与第二个 native host 中的一致性；原宿主随后继续设置回调/显示，兼顾多宿主库引用。

最终结果：Windows/Linux 完整各 368/368、0 失败、0 跳过，均带固定原生样本；桌面 Debug 分别 0 错误/10、6 个既有警告，测试 Release 均 0 错误/201 个既有警告。两平台真实 extensions 模式均退出 0，包含 YAML 重载和浅深颜色断言。证据 `windows-final/`、`linux-final/`；验证宿主 Release 增量构建各 1 个既有警告。没有重复执行未受影响的性能基准。

边界：不承诺任意手写日期格式、任意数值字符串或自定义对象自动转换。官方 demo 的图像实现忽略 CopyTo HRESULT，格式提供器为空操作；已在验证文档注明它不能承担错误传播/导出正确性验收，没有通过弱化断言来宣称这些能力通过。

性能/生命周期：转换只发生在类型不匹配的设置读取；集合生成必要的 string[]，不引入常驻任务或重复设置模型。最终完整测试带原生样本，继续覆盖卸载/GC；原生 UI、时区编辑控件、小数显示和扩展后台线程仍是明确缺口。

提交：`ed19c5c3`（`fix: restore native extension setting types after YAML reload`）。

## 2026-11-07 本轮交接（06:30，Asia/Shanghai）

实际工作窗口：04:59–06:30，约 91 分钟。连续推进 17 个独立实现/验证提交，另以本交接提交收尾；没有等待凑时长、推送、发布、修改 compose 或变更任何依赖 gitlink。

| 已完成的小步骤 | 提交 |
| --- | --- |
| 数据隔离、字体基线校正 | `a07f8de9`、`cd95845d` |
| 可复现验证、运行时清单、Linux 基线 | `3863e404`、`f3ba3701`、`3306e602` |
| 异步测试等待、弹窗异常/取消/键盘/宿主退出 | `8256f094`、`aed2fb1a`、`ba19f94b`、`7272fe5e` |
| 真实页面快照、列表/小说性能与回收基线 | `53d7623f`、`c523cba1` |
| 筛选输入/诊断选区、导航编辑器命令与文件保护 | `d68cfdcb`、`fdd6a7a2` |
| 固定原生扩展、卸载后 COM/库寿命 | `5394d441`、`bfdd51d5` |
| 颜色设置映射、YAML 重载类型恢复 | `aff89292`、`ed19c5c3` |

最终验收证据：`artifacts/m3e/2026-11-07/windows-final/` 与 `linux-final/`。SDK 10.0.401/runtime 10.0.12，桌面 Debug、测试 Release、验证宿主 Release 均构建成功；完整测试各 368/368、零跳过，固定原生宿主页面/重载检查双平台通过。既有 PE1002、AVA3001、CS/CA、AVLN 警告未屏蔽，详细数量见 P00.05i。42 张基础页面快照、30 组性能记录及扩展/导航专项证据保留在本机 artifacts；清单和原始性能 JSON 已入库。

仓库：当前迁移分支；所有本轮实现均已提交。本轮起始就存在的未跟踪 `compose/` 保留原样；无遗留的本轮未完成代码修改。三个原生交互验证宿主均已停止，headless 验证进程正常退出；常规 .NET 构建服务器可能继续驻留。独立 SDK、WSL 源码/工具链和证据目录保留供复现，没有清空个人应用数据。

阶段结论：**P00 仍为实施中，P01–P17 没有因测试通过而自动放行。** 已有 Material 局部实现继续保留；本轮主要补足行为、数据与生命周期证据，并修复验证中暴露的真实缺陷，没有开始全局资源替换。

仍未覆盖或阻塞：

- 原生 UI：三次独立窗口尝试均能读取 accessibility tree，但激活失败、截图只见桌面；CUA 明确返回缺少坐标几何。没有 IME、触摸、DPI、读屏、原生焦点/颜色弹层等通过证据。
- 生成设置：DateTimeOffset 缺少模板；double F0 显示会舍入。数据重载已经恢复，但显示/编辑完整契约未通过。数值模板位于 AutoSettingsPage 子模块，后续依赖修改应独立提交，避免本地未发布 gitlink 破坏复现。
- 固定业务数据：登录/账号切换、权限、慢请求/取消、真实图片/动画和完整查看器、下载恢复等样本尚不齐。headless 文本列表/小说性能不等于 GPU/移动端性能。
- 扩展：官方 demo 不适合验证失败传播/导出内容，安装/重启/优先级、后台线程、跨库对象和热重载压力仍需专门样本。
- 远程 CI 未运行；Linux 本机验证等价 Bash 命令已通过，PowerShell 构建脚本的 Linux CI 执行以及 macOS/Android/iOS/Browser 平台能力未覆盖。

下一轮推荐：先读取本节和 P00.05i，用现有测试/宿主复现已验收边界；优先处理 DateTimeOffset 及小数编辑模板的完整值契约，或补不依赖原生通道的账号切换/增量加载取消与失败样本。为扩展错误/导出另建可控样本。原生通道恢复后补真实页面操作，再评估 P00 是否满足 P01 的前置条件。不要仅因清单中子步骤勾选较多就标记 P00 完成。

## 2026-11-08 无人值守迁移批次

时间：2026-11-07 23:33 至 2026-11-08 01:05:47（Asia/Shanghai），约 93 分钟；基线 `fdd6bfdf`，分支 `feat/material3expressive-migration`，开始时工作区干净。按 §10.3 连续推进六个功能单元，七个代码提交（文档单元在完整回归后追加一次字体修复），最后集中记账。全程后台构建、headless 输入和离屏渲染，没有调用 computer use、全局输入或系统剪贴板，没有推送/发布及依赖 gitlink 变更。

| 步骤 / 功能单元 | 本地代码提交 | 本轮结果 |
| --- | --- | --- |
| P02.04a：查看器浮动命令栏 | `61a4d00b` | 复用 Material 命令主题，保留主项/溢出项身份、切换绑定、缩放及自动播放菜单；本地化溢出入口，键盘焦点下保持可见 |
| P04.03a：通知与 InfoBar | `5c84fad0` | Material 表面、严重度图标与 48 DIP 关闭入口；保留真实通知管理器的持久/超时/容量规则，修复关闭动画中重复执行动作 |
| P05.01a：About/Help/MCP 文档与代码操作 | `e31321ec`、`f6d5ab1f` | 支持者键盘入口、许可独立展开/外链、帮助分区；代码复制不覆盖首行，保留完整文本/滚动链；行内代码使用应用等宽字体回退并响应资源更新 |
| P04.01a：对话框 | `14c04cc4` | 保留结果/deferral/Closing 否决及宿主寿命；Material 表面、长按钮换行和紧凑布局；修复 adorner 锚点导致的不可见/不可命中、Tab 逸出及关闭后入口焦点丢失 |
| P04.04a：查看器状态遮罩 | `bee34777` | 保留原加载/错误绑定及 ProgressBar；错误表面与本地化进度名称，长错误可通过 Tab/PageDown/滚动完整阅读，清除状态恢复底层命中 |
| P04.04b：详情浮动面板键盘可见性 | `879bd0dc` | 焦点进入面板时完全可见，离开后恢复既有距离淡出；锁定、停靠及单次动作保持 |

依赖依据：复用先前 418 项完整基线、已有 Material 主题/字体/命令控件及对话框生命周期契约，只迁移具备对应证据的局部控件。保留专用查看器、通知管理器、ContentDialog、Markdown 渲染与设置生成机制；没有改账号、请求协议、MCP 工具/schema、持久化格式或原生扩展 ABI。P02/P04/P05 更新为实施中，父步骤与 P00/P01 的完整验收不因这些子步骤通过而放行。

验证环境仍为 SDK 10.0.401、Avalonia 12.1.5、M3E `859a69e5`；Windows 与 WSL Debian 13 使用隔离数据和固定原生扩展。最终 `verify-m3e.ps1` 与 Linux 同等命令完成桌面 Debug、测试 Release 构建，完整测试各 450/450、零失败/零跳过。证据根目录：`artifacts/m3e/2026-11-07-unattended/`，最终完整回归见 `windows-complete/`、`linux-complete/`；编译警告保持原有类别，未屏蔽。

页面验证：新增 `viewer-toolbar`、`documentation`、`dialogs` 三种模式均在双平台通过，每种各四组浅深/浏览模式或宽窄窗组合；受共享容器影响的 search/search-options/login 分别通过 12/9/8 组。整页捕获双平台各 42 张，文档专项保留 36 张；Windows 最终相关复测及 Linux 字体修复后的完整捕获分别见 `windows-complete/` 和 `linux-capture-fixed/`。CI 加入新模式，YAML 已解析；没有执行远程 CI。新 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化，文档链接与 diff 检查通过；最终 34 个改动源码文件的跨平台 SHA-256 一致，见 `complete-source-comparison.json` 与 `verified-source-commit.txt`。

关键失败均有修复前后证据：`dialog-before.log` / `dialog-layer.log` / `dialog-expanded.log`、`notifications-before.log`、`overlay-before2.log` / `overlay-final.log`、`pane-before.log` / `pane-fixed.log`。Linux 首次整页捕获因行内代码请求 Consolas 崩溃（`linux-final/capture.log`），通过 CCode 的 MonospaceFontFamily 资源入口修复，新增字体回退/资源更新用例，修复后全部 42 帧成功。关闭 MCP 的 Debug 构建首次沿用 Release 还原产物导致诊断工具扩展缺失；按该配置正常还原后构建通过（`no-mcp-restored-build.log`），没有修改源码绕过错误。

未覆盖：原生 IME、系统焦点/读屏、触摸/触控板、多屏 DPI、GPU，真实外部浏览器/系统剪贴板、在线 MCP 工具获取、完整查看器失败/重试及动画矩阵。headless 托管焦点和内存剪贴板不代表这些平台契约通过。未启动或恢复桌面控制通道；原生缺口继续按具体依赖追踪。

下一轮：从 P02.04 普通 CommandBar 的实际页面入口、长标签/动态溢出/禁用一致性开始，或继续 P04.04 的 Skeleton 与完整浮层生命周期；先补相应基线，再决定视觉改动。当前代码均已提交，最终文档收尾后无本轮遗留修改；不重做已验收部分，不自动恢复 computer use。

## 2026-11-08：清理独立 SDK/构建环境

按用户确认保留 `tools/Pixeval.MigrationValidation` 及应用数据隔离。沿用用户将 `global.json` 的 `rollForward` 改为 `latestMajor` 的修改；`verify-m3e.ps1` 改由 CLI 按该策略解析 SDK，移除精确等于 10.0.401 的重复限制。主计划及宿主用法同步更新；此前固定 SDK 的记录保留为历史证据。

已删除 Windows `%LOCALAPPDATA%/PixevalMigration/dotnet-10.0.401`、临时目录中的 Windows/Linux SDK 10.0.401 安装包，以及 WSL `/home/summpot/.cache/pixeval-m3e-20261107/` 下的 `dotnet`、`source`、`extensions-build`、`extensions-fixture`。删除源码副本前将其中 `artifacts` 移至同级 `source-artifacts`；其他验收产物保留，WSL 专用目录从约 3.1 GiB 降至 8.7 MiB。保留 Debian、系统工具链、验证项目、仓库产物和个人数据；历史记录中的独立 SDK/源码路径不再可用。

验证：系统 SDK `11.0.100-rc.3.26522.148`、应用 runtime `10.0.14`；共用脚本完成桌面 Debug、测试 Release 构建，固定原生扩展参与的完整测试 **450/450，零失败/零跳过**。验证宿主 Release 构建及 `inventory` 模式通过，导出 22 个导航定义、33 个页面、6 个设置组和 19 类首页来源。PowerShell 语法检查及 `git diff --check` 通过。证据：`artifacts/m3e/2026-11-08-sdk-cleanup/`。本轮未重新执行 Linux 或原生 UI 验收。

## 2026-11-08 无人值守迁移批次（01:28 启动）

时间：01:28–03:02（Asia/Shanghai），约 94 分钟；基线 `c8c68ccb`，分支 `feat/material3expressive-migration`，开始时工作区干净。按 §10.3 推进六个功能单元、八个功能提交；跨语言回归发现的导航/扩展页面问题分别追加到对应职责，最后一次收尾集中记账。全程使用后台构建、隔离 headless 输入和离屏渲染，未调用 computer use、全局输入或系统剪贴板；没有推送、远程发布、依赖 gitlink 变更或恢复已删除的独立 SDK/WSL 源码。

| 功能单元 / 步骤 | 本地功能提交 | 本轮完成范围 |
| --- | --- | --- |
| 普通命令栏，P02.04b | `d2090cf0` | 共享本地化溢出入口、完整溢出长标签；保留命令实例/参数、CanExecute、Toggle 双向状态与动态次级项 |
| 导航编辑器，P06.06a | `54aa1895`、`f76daf9b` | Material 编辑边界、宽窄布局、诊断/参考区滚动；保留同一编辑器、选区、撤销、文件保护；页面复制输出有效 YAML；为本地化长命令预留溢出槽宽 |
| Skeleton，P04.04c | `6cc54041` | Material 表面与 shimmer；自身/祖先隐藏、卸载和换模板停止无限动画，重新显示恢复，退订后可回收；保留真实列表/头像加载状态 |
| 作品工具栏/选择，P08.02a/03a/04a | `7f0c2366` | 紧凑排序/筛选布局，选择开关双向同步；全选/反选/清空、刷新、替换源及附加命令；不透明卡片上可见的键盘焦点与回收检查 |
| 扩展管理，P05.02a | `ac175e21`、`fc6bc235` | Material 卡片、长名称/作者、具名启停、优先级和待卸载/取消的文件往返；管理栏长标签可读；空串/空白帮助地址隐藏入口，有效帮助目标保留 |
| 收藏标签，P03.04a | `80c61b81` | 紧凑新增编辑器、具名图标、长标签/去重/取消/隐私和十标签上限；真实 Flyout 尺寸适配、异步确认去重、失败重试、Escape/迟到完成与事件退订 |

收尾同时将新增标签输入的 `Watermark` 改为 Avalonia 12 的等价 `PlaceholderText`，保持同一翻译资源，消除本轮引入的 AVLN5001；该改动已包含在最终四语言标签检查和构建中，不为一行兼容性清理另拆提交。新增字符串写入四语言 JSON，并通过原 `Language.tt` 生成资源标识。T4 工具仅装在 artifacts 工具目录；默认临时目录权限失败后使用本批次临时目录完成生成，没有手改生成文件。

依赖依据：复用 SDK 清理后 450 项完整基线、既有 Material 主题及真实命令/列表/编辑器实现，补对应行为证据后实施局部迁移。没有替换虚拟化、数据源、导航键/图标序列化、扩展 ABI、账号协议或 MCP schema。父步骤及 P00/P01 的完整验收没有因本轮子步骤通过而放行。

证据根目录：`artifacts/m3e/2026-11-08-unattended/`。系统 SDK `11.0.100-rc.3.26522.148`、应用 runtime `10.0.14`，Avalonia `12.1.5`、M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终 `./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-unattended/windows-complete -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建，分别 0 错误/6 和 201 个警告；完整测试 **462/462，零失败、零跳过**，TRX 和工具链/依赖/原生样本记录均在 `windows-complete/`。警告数量受增量构建范围影响；规范化警告文本与 SDK 清理基线相比没有新增项，见 `warning-delta.txt`，未屏蔽既有警告。

最终本地 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-unattended/native-aot-complete` 成功。`native-aot-complete-header.json` 和 SHA256 记录确认 x64 PE32+、CLR 头 RVA 为零；没有启动该可执行文件。既有依赖的 IL2026/IL3050 等裁剪/动态代码警告仍保留在构建日志中，编译成功不等于原生启动或完整裁剪运行时矩阵通过。

四语言验证使用新增 `PIXEVAL_MIGRATION_CULTURE`，由真实 App 资源加载语言，记录实际文化/runtime/OS；不存在的翻译语言被拒绝，单项缺译仍遵守产品回退规则。`zh-Hans/en-US/fr-FR/ru-RU` 各通过 navigation 42 条契约、extension-management 4 组、work-selection 12 组、bookmark-tags 10 组。最终路径与数量见 `locale-validation-summary.json`；俄语导航在 `localized-final-ru-RU-navigation/`，其他最终样本在 `locale-review-<culture>-<mode>/`。覆盖浅深主题、宽窄窗、作品三种布局和插画/小说标签；托管扩展元数据与原生 ABI 样本分开，文本哨兵没有作为 DLL 加载。

受共享控件影响的页面回归保留在 `final-*`：整页捕获 42 帧、查看器工具栏 4 组、搜索 12 组、高级搜索 9 组/19 个实际引擎请求、登录 8 组均通过。局部语言修正后的导航/扩展截图由上述最终专项目录补充。`native-extension-final/` 验证固定 C++ 样本的 15 个接口、8 类设置、Unicode/字节流及 YAML 类型往返；最终完整测试继续包含原生样本。普通命令栏相关测试 34 项、Skeleton/主题/来源寿命 19 项、作品键盘焦点 2 项亦有专项日志，并已纳入完整回归。未重复运行不使用本轮实际模板的旧文本性能样本；动画时钟/回收有专项断言，GPU 和完整业务页面性能仍待验收。

关键失败与修复证据：导航参考复制原先输出记录对象字符串（`navigation-copy-before.log`），紧凑工具栏筛选框覆盖右侧命令（`work-compact-before.log`），收藏新标签输入超出窄窗（`bookmark-before.log`），提交时禁用焦点控件使 Escape 路由丢失（`bookmark-lifetime2.log`）。跨语言检查又发现俄语“插入文件夹”位于窗口外（`locale-ru-RU-navigation.log`），以及空帮助地址产生无效入口（`localized-final-ru-RU-extension-management.log`）；最终专项均验证修复。收藏标签有意触发回调失败，保留 App 异常日志并断言可恢复重试，不把该固定异常误记为产品失败。

验证宿主新增模式及俄语导航回归已接入 CI；工作流 YAML 和四段 PowerShell 语法检查通过，未执行远程 CI。改动 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化；文档链接及 `git diff --check` 通过。`verified-source-hashes.json` 保存 31 个改动源码/宿主/CI 文件的 SHA256，最终检查与验证时一致。构建/测试/headless 进程正常退出，常规构建服务器可继续驻留；本轮代码和文档均由本地提交收尾，验证产物保留。

未覆盖与下一步：本轮 WSL Debian 没有系统 dotnet/rsync，未重建已删除环境，也没有重新验证 Linux；macOS/移动端/Browser 和远程 CI 同样未运行。原生 IME、系统焦点/剪贴板/读屏、触摸、DPI、GPU、实际收藏或批量业务写入、扩展安装/帮助或目录实际打开/重启删除仍待验收。导航及扩展页的槽宽配置只恢复已测语言/默认字体下的可达性，上游普通命令栏不逐项测量宽度的缺口仍存在，P02.04 不勾选完成。下一批可独立处理普通栏实际测量/字体缩放方案，或为 P08 批量业务、分页/账号切换与取消建立固定服务样本；继续沿用后台验证，不自动恢复 computer use。


## 2026-11-08 无人值守迁移批次（03:20 启动）

时间：03:20–05:00（Asia/Shanghai），约 100 分钟；基线 `27aaf5f3`，分支 `feat/material3expressive-migration`，开始时工作区干净。按 §10.3 自选登录、搜索及收藏/排行头部五个功能单元，形成九个代码提交；已提交后新发现的问题按原职责追加修复，最后集中记账一次。全程使用后台脚本、隔离假账号/固定 HTTP 和 headless 输入/渲染，没有调用或恢复 computer use，没有推送、远程发布、真实账号写入、依赖 gitlink 变更或重建已删除的独立 SDK/WSL 环境。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 登录，P07.01a | `fb6dc867`、`d61d79c3`、`206427a0` | Material 表面、宽窄/短窗、账号选择与模型恢复、手工令牌修改/清空、忙碌状态；修复首字符被旧选择回写清空；内外层无障碍 Value 及变更事件遮罩，账号列表/预览使用显示名，空名称回退账号 ID，辅助写入/展开/折叠仍可用 |
| 高级搜索，P09.04a/05a | `36bb2fb5` | 插画/小说纵向具名字段与 Material 表面；保留每页 28 条原绑定、参数矩阵、禁用值和编辑器；SymbolComboBox 将显式名称传入实际选择器，未命名时保留选项描述回退 |
| 搜索首页，P09.03a | `cf92ac3b` | 长标签/翻译换行、热门类型响应布局与具名入口；固定/取消固定/删除、SQLite/设置往返、内存剪贴板、搜索/热门单次路由 |
| 收藏页，P09.02a | `d78f2bc4`、`ef195ade` | 首次请求保留指定标签；宽窄选择器及完整下拉名称；新旧标签响应归属、失败重试、卸载/重挂载及加载期间选择保留；新来源缺少当前标签时不继承旧数量 |
| 排行榜，P09.02b | `c22a11de` | 长译文及宽窄字段；默认小说入口读取小说设置；29 个受支持榜单模式、日期键入/日历点选、未来/无效日期提示、清空回退与单次刷新 |
| Markdown 测试就绪检查 | `d4552b7f` | 命中测试前捕获实际渲染帧，排空 headless 派发/渲染工作；保留严格滚动祖先断言并补充命中诊断，未修改产品滚动逻辑 |

主计划仅新增上述局部完成项及 P07/P09「实施中」状态，父步骤保持未完成；验收文档仅补实际新增契约，宿主文档补新模式及输入检查。新增资源沿用四语言 JSON 和 Language.tt 生成；法语原本缺失的搜索字段继续按既有规则回退，不把本轮新增标题翻译记作完整法语覆盖。没有改变数据格式、导航键、账号协议、扩展 ABI 或虚拟化算法。

证据根目录：`artifacts/m3e/2026-11-08-batch-0320/`。系统 SDK `11.0.100-rc.3.26522.148`、应用 runtime `10.0.14`，Avalonia `12.1.5`、M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终 `./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-0320/windows-closed -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建及完整测试 **462/462，零失败、零跳过**；原生扩展样本 SHA256、依赖、工作区及 TRX 均已记录。最终源码哈希和提交单独记录。

最终 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-0320/native-aot-closed` 成功，日志在 `native-aot-closed.log`。PE 检查确认 x64 PE32+、CLR 头 RVA/size 均为零，八个新增/修改的本地化 JSON 与发布副本逐字节一致；SHA256 见 `native-aot-closed-header.json`，没有启动 EXE。保留既有 IL2026/IL3050 等裁剪/AOT 警告；构建成功不代表原生启动及完整裁剪运行时通过。规范化警告对照见 `warning-delta.json`、`warning-baseline-confirmation.json`，增量范围带出的 CS3021/CS9113 已存在于前批日志，没有屏蔽警告；最终构建与本轮前次完整构建均为 75 条规范化唯一警告，无增减，见 `warning-closure-delta.json`。

`zh-Hans/en-US/fr-FR/ru-RU` 各通过：login 4 组布局/辅助接口 + 8 组登录生命周期；search-options 8 组字段交互 + 9 组参数契约/19 个引擎请求；search-page 4 组；bookmark-page 4 组；ranking-page 4 组及小说默认入口；受共享选择器影响的 work-selection 12 组。24 个最终目录、契约与截图数量见 `locale-validation-summary.json`；登录最终为 `login-protected-<culture>/`，收藏为 `bookmark-complete-<culture>/`，排行为 `ranking-final-<culture>/`。共享控件回归另有 `search-page-completion-regression/` 12 组和 `capture-final/` 42 帧；最后的登录辅助接口修复由新登录截图补充。原生键盘/读屏未以这些托管接口测试代替。

关键失败证据保留：`login-edit.log`/`login-draft.log` 的手工编辑丢失、`login-privacy-before.log` 与 `login-unnamed-before.log` 的普通/空名称账号无障碍明文暴露、`search-page-bounds-before.log` 的窄窗长标签溢出、`bookmark-before.log` 的初始标签丢失、`bookmark-count-before.log` 的旧来源数量、`ranking-before.log` 的默认小说模式异常，以及 `ranking-date/future-date-Light-360.txt` 的未来日期被编辑器接受却被引擎拒绝。日期 DisplayDateEnd 仅限制视口，现用局部 BlackoutDates 与现有日期错误事件保留合法值并提示；登录辅助接口没有继承会发布原始 Text 事件的默认 AutoCompleteBox peer。失败场景均有修复后行为断言。

首次完整运行 `windows-complete/` 为 461/462，Markdown 滚轮测试命中祖先失败；单独重跑及仅增加诊断的完整运行均通过，未确定复现根因。保留原始失败，增加实际帧就绪检查后完整回归通过，最终仍为 462/462。部分宿主构建撞到仍在运行的 headless/AOT 进程而出现 Windows DLL/PDB 锁；等待进程退出后构建通过，没有绕过构建或弱化断言。标签固定失败响应产生的应用错误日志属于预期负例，均断言保留输入并可恢复。

新增 search-page/bookmark-page/ranking-page 已接入现有 Windows/Ubuntu CI 模式列表；本轮只执行本地 Windows。改动 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化；工作流 YAML/PowerShell、JSON、文档链接及 `git diff --check` 通过。`verified-source-hashes.json` 保存 33 个最终代码/宿主/CI 文件，`static-validation-final.json` 记录收尾检查。常规构建服务器可驻留，验证进程正常退出；本轮修改通过本地代码及一次文档提交收尾。

未覆盖：原生 OAuth/WebView、IME、系统焦点/读屏/剪贴板、多屏 DPI、触摸/GPU、Linux/macOS/移动端/Browser、远程 CI；真实服务写入、完整作品分页/账号切换、收藏订阅、系列/特辑及完整搜索结果页。Mako EngineHandle 取消约束枚举和响应归属，不能中断已发出的 HTTP；空页的内部 next_url 行为未据非空固定样本外推。日期测试仅使用当前时区。下一批建议从 P07.03/P09.02 的账号切换、收藏订阅和完整作品分页取消建立固定服务基线，或继续 P09.01 动态页面；沿用后台验证，不自动恢复 computer use。


## 2026-11-08 无人值守迁移批次（05:01 启动）

时间：05:01–06:32（Asia/Shanghai），约 91 分钟；基线 `ce21ffae`，分支 `feat/material3expressive-migration`，开始时工作区干净。依 §10.3 自选六个完整功能单元，逐个验证后本地提交，结束集中记账一次。全程使用后台脚本、固定 HTTP、隔离数据目录和 headless 输入/渲染，没有调用或恢复 computer use，没有推送/发布、真实账号写入、系统剪贴板操作或启动桌面/AOT 产物。依赖 gitlink、设置格式、导航键、扩展 ABI 及虚拟化算法保持不变。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| SauceNao，P09.06a | `ff03f566` | Material 选图/粘贴/预览与错误提示；无效替换保留原图，API Key 门控、流/文件所有权、取消与迟到结果隔离；结果页限流/服务错误/无效 JSON 内联重试，响应释放及单项详情取消 |
| 用户卡片与来源，P08.01a/P09.01a | `03b8444d`，内部 Tab 修复随 `1dd6beba` | Material 卡片、长用户名、具名头像菜单、单次资料导航；关注/取消标签、复制和隔离数据库屏蔽；推荐/搜索/关注/粉丝/好P友/相关用户的参数、刷新、分页及模型寿命 |
| 系列卡片与来源，P08.01b/P09.02c | `1dd6beba` | 长标题不遮挡作者/最新内容，卡片与子动作分别导航；内部 Tab/Shift+Tab、平台菜单键/右键、复制；漫画/小说来源与分页/切换/关闭；修复最新插画详情遗漏取消令牌 |
| 关注与好P友作品，P09.01b | `0460cb94` | 类型/隐私字段显示可读文本与用途名称；插画/小说参数、刷新/分页、旧源归属、切类型释放、失败重试及空状态 |
| 特辑卡片与来源，P08.01c/P09.02d | `e1a420db` | Material 卡片、两行标题、分类对比度/提示和缺图；Tab/Shift+Tab、Enter/Space/指针单次 Click；原文章 URL 绑定、分页去重、替换/关闭后旧源清理 |
| 推荐/新作/投稿共享类型栏，P09.01c | `0b854286` | 具名可读类型选择；插画/漫画/小说原端点及参数、键盘切换、分页/刷新/空结果与关闭；投稿原订阅入口可见性保持，未执行订阅业务 |

主计划只更新以上局部子项和 P08/P09 阶段说明，父步骤仍未勾选。验收文档增加 F08.4–6、F09.4–7 和 F12 输入/结果契约，宿主文档记录六个新模式、输出与证明边界。新增 SauceNao 字符串使用四语言 JSON 并运行 Language.tt；法语原有缺译仍按产品规则回退，没有宣称完成全部翻译。仅验证宿主为 Avalonia 12 存储假对象启用 `AvaloniaAccessUnstablePrivateApis`，产品项目未新增此配置。

证据根目录：`artifacts/m3e/2026-11-08-batch-0501/`。系统 SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`，M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终命令 `./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-0501/windows-final -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建及完整测试 **466/466，零失败、零跳过**；TRX、SDK/依赖/提交记录和原生样本 SHA256 在 `windows-final/`，样本哈希为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。此前 `windows-complete/`、`windows-closed/` 亦通过，分别对应后续功能加入前的源码；最终结论以 `windows-final/` 为准。

最终 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-0501/native-aot-final` 成功，日志在 `native-aot-final.log`。`native-aot-header.json` 记录最终路径/SHA256、x64 PE32+、CLR 头 RVA/size 均为零，四个 Search.json 发布副本与源码逐字节一致；没有启动 EXE。既有 IL2026/IL3050/IL3053 等裁剪/AOT 警告保留，不将构建当作原生运行时通过。与上一批最终构建的规范化唯一警告对照为 75→75、无增减，见 `warning-delta.json`。

`zh-Hans/en-US/fr-FR/ru-RU` 各通过：saucenao 10 组、user-pages 29 组、series-page 8 组、work-feeds 24 组、spotlight 4 组、work-sources 36 组，共 **444 组**。24 个最终目录、契约文件、文化/runtime 和 956 张过程截图见 `locale-validation-summary.json`。中文最终路径依次为 `saucenao-closed/`、`user-pages-traversal/`、`series-closed-zh-Hans/`、`feeds-final/`、`spotlight-closed-zh-Hans/`、`sources-final-zh-Hans/`，其他语言的最终映射以该 JSON 为准。后续独立共享类型栏改动未修改前五个单元；新增模式均接入 Windows/Ubuntu 工作流，远程 CI 未运行。

相邻回归为 `regression-work-selection/` 12 组、`regression-viewer-toolbar/` 4 组、`regression-search/` 12 组，均通过。SauceNao 专项测试日志 `saucenao-tests.log` 为 15/15，其中四个新增输入用例已计入完整测试。渲染抽查包括长译文窄窗错误/重试、系列内部按钮、用户长名、特辑分类/缺图、推荐/投稿类型字段；截图只作视觉补充，输入、请求和资源归属由断言验证。

关键失败保留：`input-before.log` 的无效图片替换破坏选择/无法恢复；`users-before.log` 与 `series-before.log` 的卡片键盘入口缺失；`series-before/` 的长标题遮挡最新内容；`series-keyboard.log` 的插画详情未取消；`series-tab.log` 的 ListBox 默认 Once 跳过内部按钮；`feeds-before.log`、`sources-label-before.log` 的类型字段缺少可读用途；`spotlight-before.log` 的文章动作绑定缺失。最终专项均验证修复。`series-actions.log` 最初假设 Shift+F10，核对 Avalonia headless 平台配置后改测默认 Apps 菜单键，未为测试新增产品键盘分支；`sources-before.log` 最初将默认 filter 错写为 for_ios，按实际 ForAndroid 配置纠正后才记录字段基线。旧构建进程导致的过期 XAML 结果已通过重建后验收区分；固定不可用作品/失败 feed 产生的应用错误日志属于预期负例，不当作未预期错误。

改动 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化；工作流 YAML/四段 PowerShell、结构化资源、文档本地链接及 `git diff --check` 通过。`verified-source-hashes.json` 保存 44 个改动源码/宿主/CI 文件；`static-validation.json`、`workflow-powershell-validation.json` 和 `final-state.json` 记录收尾证据。验证进程已退出，常规构建服务器可驻留。功能单元按职责提交，批次文档另做一次收尾提交，不补写文档自身哈希。

证明边界与下一步：headless 的内存剪贴板、存储假对象及 NoopLauncher 不代表系统选图/剪贴板/浏览器、IME、原生焦点/读屏、Shift+F10、触摸、DPI/GPU 或其他平台通过；Linux/macOS/移动端/Browser 和远程 CI 本轮均未运行。Mako EngineHandle 取消限制枚举/后续分页及响应归属，不等于中断在途 HTTP，也不外推非空固定页到空页内部 next_url 的全部行为；SauceNao 增量行为串行化来源，故意忽略取消的旧传输需先完成才能观察新源请求。漫画推荐保留 Mako 当前与插画相同的端点映射，没有验证服务端分类。完整 SauceNao 供应方匹配信息/外链、用户关注失败、系列监视/详情、投稿订阅/账号切换、完整卡片与性能矩阵仍待验收。下一批优先为 `WorkRelatedPage` 和投稿/收藏订阅建立固定服务基线，再补账号切换及失败矩阵；沿用后台验证，不自动恢复 computer use。


## 2026-11-08 无人值守迁移批次（06:35 启动）

时间：06:35–08:05（Asia/Shanghai），约 90 分钟；基线 `fc3c80d1`，分支 `feat/material3expressive-migration`，开始时工作区干净。依 §10.3 自选作品卡片、相关作品、历史、首页展示/编辑与来源参数五个功能单元，逐个验证、审查后本地提交，结束统一记账一次。既有主题、输入控件、隔离账号/HTTP 与共享源基线支持本轮局部工作，不将前置阶段或整个 P08/P09/P10 宣称完成。全程使用后台脚本与 headless 输入/渲染，没有调用或恢复 computer use，没有全局输入、系统剪贴板操作、真实账号写入、推送或远程发布；未启动桌面/AOT 产物。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 插画/小说卡片，P08.01d/P08.03b | `2c9075ad` | Material 表面、具名收藏、可见焦点、小说标题/统计/标签布局；Click 统一指针/键盘，行模式 Enter/Shift 选择；禁用收藏不穿透打开，菜单/标签弹层焦点和模型复用后的迟到收藏隔离 |
| 相关作品，P09.01d | `02ebcb2b` | 零 ID 使用对应作品类型空源；插画/小说端点与 ID、分页去重、刷新、错误重试/空结果、关闭及共享首页预览所有权 |
| 历史/稍后观看，P08.05a | `54d194e7` | 具名完整类型栏；真实隔离 SQLite 的排序、键盘切类型、同 ID 不同类型、更新时间、重开/删除、增量滚动与关闭后通知隔离 |
| 首页卡片/局部编辑，P10.01a/P10.03a/P10.04a | `36ac1e83`、`c5e5b078` | 四类预览、标题/占位对比度、自定义背景、具名打开/删除；编辑/卸载/关闭使旧打开意图失效，单图/小说失败不伪装空成功；真实键盘选择/位置编辑/删除及原 YAML 重读；收尾截图新发现的俄语面板标题裁切追加换行修复 |
| 首页来源参数，P10.02a | `8777b03a` | 19 类来源字段集合、具名键盘输入、完整枚举文字、默认账号和精确草稿映射；无效 ID/空搜索拒绝，未来排行日期由控件与模型双重校验；不隐式请求或保存 |

主计划更新以上局部子项和阶段说明，父步骤仍未勾选；验收文档增加 F08.7、F09.8、F13.3–4、F25.2，宿主文档记录五个新模式及证明边界。没有改动数据库/布局序列化含义、导航键、扩展 ABI、虚拟化算法或依赖 gitlink。法语缺译仍按产品原有规则回退，未声明翻译全覆盖。

证据根目录：`artifacts/m3e/2026-11-08-batch-0635/`。系统 SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`，M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终命令 `./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-0635/windows-final -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建与完整测试 **466/466，零失败、零跳过**。TRX、SDK/依赖、提交/工作区记录在 `windows-final/`；样本 SHA256 为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。构建规范化唯一警告对照为 **75→75，无增减**，见 `warning-delta.json`；该对照仅比较桌面/测试构建，不包含 AOT 裁剪警告。

标题收尾仅修改 XAML 换行和对应宿主断言，不重复完整行为测试；重新构建受影响宿主、桌面 Debug，并运行四语言首页流程，日志为 `home-heading-build.log`、`desktop-heading-build.log`、`home-heading-*.log`。上述完整测试对应标题换行前的 `8777b03a`，最终源码的新增标题契约由收尾宿主验证。

`dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-0635/native-aot-heading` 最终本地构建成功，日志为 `native-aot-heading.log`；标题修复前的 `native-aot-final/` 亦通过，最终产物以 heading 目录为准。`native-aot-header.json` 保存 SHA256、x64 PE32+ 和 CLR 头 RVA/size 均为零的核对结果；没有启动 EXE。既有 IL2026/IL3050/IL3053 等裁剪/AOT 警告保留，构建成功不代表原生运行时通过。

最终离线证据合计 **520 组**：`work-cards` 四语言各 8 组，`history-pages` 各 17 组，`home-cards` 各 23 组，`home-parameters` 各 76 组，`work-related` 中文 24 组。语言为 `zh-Hans/en-US/fr-FR/ru-RU`；17 个最终目录、契约文件、文化/runtime 与截图计数在 `locale-validation-summary.json`。中文最终目录依次为 `cards-final-zh-Hans/`、`history-isolation/`、`home-heading-zh-Hans/`、`home-parameters-date/`、`related-final-zh-Hans/`；其余语言映射以 JSON 为准。相关作品改动只涉及类型/所有权，无新文案，未重复四语言运行。新增模式已加入 Windows/Ubuntu 工作流，远程 CI 本轮未运行。

相邻回归 `cards-selection/` 12 组、`cards-bookmark-tags/` 10 组和参数改动后的 `home-cards-adjacent/` 23 组通过。专项测试 `cards-tests.log` 26/26、`history-tests.log` 21/21、`home-tests.log` 6/6 通过；这些既有测试已包含在最终完整测试中，不累加为新测试数。历史额外滚动场景用 125 条记录跨越 SQLite 单次 100 条页面；首页编辑使用真实页面与原 YAML，但数据库/YAML 重读不等同完整应用重启。截图抽查涵盖小说长标签/统计、类型字段、首页编辑数值、标题/占位对比度与俄语窄窗参数；截图只补充行为断言。

关键失败证据保留：`cards-before.log` 的 Enter 未打开作品；`home-initial.log` 的单详情失败被当成空成功；`home-editor/` 暴露数值字段被窄列挤掉；`home-parameters-before.log` 的未来日期可以替换有效日期。最终专项覆盖相应修复。相关作品早期夹具错误地假设旧 HTTP 未完成时立即启动新请求，改为按现有串行引擎先完成旧传输，同时保留旧源立即替换与结果隔离断言；历史初始类型改为在页面构造前设置原默认值，数据库隔离断言也考虑作品导航按原规则写入浏览历史。这些夹具调整未改变产品服务语义，早期失败目录不作为最终通过证据。

改动 XAML 已经 XamlStyler，相关 C# 做 whitespace 格式化；工作流 YAML、四段 PowerShell、文档本地链接和 `git diff --check` 通过。`verified-source-hashes.json` 固定 24 个源码/宿主/CI 文件；`static-validation.json`、`workflow-powershell-validation.json` 和 `final-state.json` 记录收尾结果。验证进程正常退出，常规构建服务器可驻留。批次文档另作一次收尾提交，不补写自身哈希。

未覆盖与下一步：原生 IME、系统焦点/读屏/剪贴板/浏览器、Windows Shift+F10、触摸/DPI/GPU、Linux/macOS/移动端/Browser 和远程 CI 仍待验收。Mako 的取消限制枚举、后续分页和响应归属，不中断已发出的 HTTP，串行加载需等待旧传输；不外推固定非空页至空页内部 next_url 的所有行为。历史清空确认弹窗、批量收藏/保存/浏览器业务、完整卡片性能仍待验收；来源参数的有效结果只验证草稿，全部 19 类有效添加后的请求、完整账号切换、原生拖动/缩放/碰撞和应用重启仍待验收。下一批优先延伸 P10.02/P10.04 的有效添加与来源生命周期，再补账号切换；沿用后台验证，不自动恢复 computer use。


## 2026-11-08 无人值守迁移批次（08:06 启动）

时间：08:06–09:37（Asia/Shanghai），约 91 分钟；基线 `3b65a513`，分支 `feat/material3expressive-migration`，开始时工作区干净。依 §10.3 自选五个功能单元，逐个验证后本地提交，结束统一记账一次。全部使用后台脚本、隔离数据、固定 HTTP 与 headless 输入/渲染，没有使用或恢复 computer use，没有全局输入、系统剪贴板操作、真实账号写入、推送或发布，也没有启动桌面/AOT 产物。`compose/`、依赖 gitlink、数据格式、导航键、扩展 ABI 和虚拟化算法未改动。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 首页有效来源与详情寿命，P10.02b/P10.04b | `4d67d02a` | 全部 19 类来源×两种作品选项实际添加、首请求参数、非空预览、原目标/共享源、YAML 重读和删除；四种单详情传递取消令牌，用户/系列默认错误记录不伪装成功 |
| 用户详情，P11.01a | `507a55d7` | Material 资料表面、完整长名/介绍键盘滚动、ID/链接复制、关注/私密/取消/屏蔽及五个列表；共享忙状态、失败重试、关闭请求取消和旧账号隔离 |
| 系列详情，P11.03a | `039659c7` | 漫画/小说标题/介绍与键盘滚动、追更/取消原载荷、溢出后的命令上下文、互斥/失败重试/旧账号隔离；注册的页面关闭路由释放列表并取消请求，不创建下载订阅 |
| 作品信息，P11.02a | `b763b2d2` | 完整/精简面板长作者/标题/统计/标签；内外滚动区键盘可达、具名 ID 复制、长译文的原文搜索/复制/屏蔽和作者导航；插画面板固定/展开/收起、原页面与命令实例保持 |
| 评论发送，P11.05a | `1fde2321` | 插画/小说评论和回复的原文本/贴图载荷、共同忙状态、失败保留与重试、成功不清除新编辑；卸载/上下文/窗口取消、旧账号隔离；表情光标插入、分类方向键/标题与 2:1 贴图渲染 |

主计划仅增加以上局部完成项、调整已被本轮证据覆盖的缺口及 P11「实施中」状态，父步骤继续未勾选。验收文档增加 F13.5、F14.3–5、F15.3，宿主文档记录五个新模式的真实输入/服务契约与证明边界。复制 ID、发送失败和表情入口新增字符串覆盖四语言 JSON，并通过 Language.tt 生成；法语既有缺译继续按原规则回退，没有宣称完整翻译覆盖。

证据根目录：`artifacts/m3e/2026-11-08-batch-0806/`。系统 SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`，M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。`./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-0806/windows-final -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建及完整测试 **466/466，零失败、零跳过**。TRX、SDK/依赖、提交与工作区快照在 `windows-final/`；原生扩展样本 SHA256 为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。与上一批最终构建的规范化唯一警告比较为 **75→75，无增减**，见 `warning-delta.json`；不包含 AOT 裁剪警告。

`dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-0806/native-aot-final` 本地构建成功，日志为 `native-aot-final.log`。PE 检查确认 x64 PE32+、CLR 头 RVA/size 均为零，八个本地化 JSON 发布副本与源码逐字节一致；路径/SHA256 在 `native-aot-header.json`，未启动 EXE。既有 IL2026/IL3050/IL2104/IL3053 等警告保留，构建不等于原生启动或完整裁剪运行时验收。仅比较 IL 裁剪/AOT 警告为 46→46、无增减，见 `aot-trim-warning-delta.json`；增量发布少重发普通编译警告不记作警告消除。

最终离线证据共 **275 组**：首页有效来源中文 46 组；用户详情四语言各 8 组；系列详情各 11 组；作品信息各 20 组；评论发送中文 19 组、其他三语言各 18 组。语言为 `zh-Hans/en-US/fr-FR/ru-RU`。17 个最终目录、契约文件、文化/runtime 与截图数见 `locale-validation-summary.json`；中文最终目录依次为 `series-adjacent-home-sources/`、`user-keyboard-zh-Hans/`、`series-lifetime-zh-Hans/`、`work-info-comment-regression/`、`comment-window-close/`。额外的窗口关闭用例只增加宿主断言，完整测试及 AOT 对应相同产品源码，无需重复产品构建/完整回归。

相邻回归 `home-cards-regression/` 23 组、`user-pages-regression/` 29 组、`series-adjacent-series-page/` 8 组及 `viewer-toolbar-final/` 4 组均通过；首页共享系列目标关闭及评论签名变更后的作品面板已纳入上述最终目录，不再重复累加。新模式均加入现有 Windows/Ubuntu 工作流，本轮只执行本地 Windows。所有关注、追更、评论及屏蔽只作用于固定 HTTP/隔离数据；复制只使用 headless 内存剪贴板。

关键证据：`home-sources-cancellation-before.log` 的单详情缺取消、`home-detail-failure-before.log` 的默认用户记录；`user-details-before.log` 的窄窗布局、`user-details-layout.log` 的竞争关注；`series-details-before.log` 的标题空间和 `series-details-diagnostic.log` 中可见取消追更按钮失去 Command/DataContext；`work-info-before.log` 的介绍滚动区不能聚焦。评论发送的旧提前清空行为由源码审查定位；`comment-send-initial/`、`comment-send-complete/` 验证修复后业务，`comment-picker-zh-Hans/` 截图又发现分类标题零尺寸，最终以有限宽度的本地 TabControl 和可见尺寸断言修复。非正方形贴图用固定 160×80 色图及截图色块边界验证实际比例。早期夹具对当前账号私密收藏、弹出菜单开闭和已有预译文的假设已按实际产品契约纠正，没有删除动作或弱化最终断言。

修改的 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化；工作流 YAML/PowerShell、结构化资源、文档链接和 `git diff --check` 通过。最终源码哈希见 `verified-source-hashes.json`，静态检查见 `static-validation.json`/`workflow-powershell-validation.json`，收尾状态见 `final-state.json`。运行时导航、页面、设置与首页来源清单和基线完全一致，见 `inventory-comparison.json`；宿主无效模式返回 1 且不创建数据，帮助文本包含全部新增模式与原 work-feeds。功能提交与一次批次文档提交分开，不补写文档自身哈希。

未覆盖与下一轮起点：原生 IME、系统焦点/读屏/剪贴板/浏览器、触摸/DPI/GPU、Linux/macOS/移动端/Browser 和远程 CI 仍待验收。普通 Mako 引擎的取消限制枚举/后续分页及响应归属，不等于中断在途 HTTP；本轮直接详情/关注/追更/发送请求传递的令牌另有断言。首页单小说导航后的正文使用独立共享缓存，其关闭取消未完成；YAML/数据库重读不等同完整应用重启，账号 A→B 的迟到隔离不代表完整刷新/切换矩阵。UserBasicInfoPresenter、WorkSeriesInfoPane 导航、面板收藏/下载业务、完整评论分页/权限/删除与真实服务仍待验收。下一批优先 P11.04 评论列表、回复导航与删除权限，或补 WorkSeriesInfoPane 的完整系列导航；保持后台验证，不自动启用桌面控制。下一步只读入口与需复现的删除回调重绑定风险记录在 `next-step-review.json`，不作为本轮已验证故障。


## 2026-11-08 无人值守迁移批次（10:04 启动）

时间：10:04 启动（Asia/Shanghai），本轮约 90 分钟；精确起止时间见证据根目录的 `final-state.json`。基线 `262736b0`，分支 `feat/material3expressive-migration`，开始时工作区干净。按 §10.3 自选五个完整功能单元，逐个验证、审查后本地提交，结束统一记账一次。全程后台脚本、隔离数据和 headless 输入/渲染，没有调用或恢复 computer use，没有全局输入、系统剪贴板操作、真实账号写入、推送或远程发布，也未启动桌面/AOT 产物。依赖、子模块、`compose/`、导航键、持久化格式和扩展 ABI 未改动。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 评论列表，P11.04a | `3bba1f75` | Material 评论行、本人删除权限/互斥/失败重试、原文本与贴图、分页边界去重、两级回复/返回保留；重绑定、换源、换账号和关闭隔离迟到删除/加载，错误与空页区分 |
| 系列信息条，P11.03b | `6698d3bf` | 漫画/小说系列及前后作品入口、原类型/ID、缓存与 ID 回退、完整标题提示；切换/释放取消插画上下文，失败保持已知系列；真实信息面板布局 |
| 下载任务页，P12.01a/P12.02a | `ff69b8f3` | 响应式筛选、实时搜索/状态变化、选择与批量动作、七种状态、溢出命令绑定/关闭、错误和隔离文件删除；真实下载跨完整页面重建不重启 |
| 订阅编辑器，P12.03a | `70ddfe45` | 七种类别/工作类型组合、原参数及持久化身份、重复添加、初次/单个/全部空源同步；无效目标不落库，添加互斥、保留新草稿、取消与旧账号隔离；排队同步跨编辑器关闭，删除拒绝迟到回写 |
| 下载文件夹，P12.01b | `d10cb8be` | Material 卡片、完整名称提示、文字统计及部分子计数更新、空状态/动态来源、进入/返回和文件夹菜单归属；补齐文件夹及任务列表内部 Tab 入口 |

主计划新增上述局部完成项，将 P12 改为实施中；父步骤继续未勾选。验收文档补 F14.6、F15.1、F16.1–4、F17.1–3 的实际证明范围，宿主文档新增五个模式。新增文案覆盖四语言 JSON，经 Language.tt 生成；既有法语缺译仍沿用回退，未声明翻译全覆盖。

证据根目录：`artifacts/m3e/2026-11-08-batch-1004/`。系统 SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`、M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终 `./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-1004/windows-final -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建及完整测试 **466/466，零失败、零跳过**。TRX、SDK/依赖和工作区快照在 `windows-final/`，原生扩展样本 SHA256 为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。

最终 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-1004/native-aot-final` 本地构建成功。`native-aot-header.json` 保存 EXE 的 SHA256、x64 PE32+、CLR 头 RVA/size 均为零及 16 个资源发布副本逐字节一致的证据；没有启动 EXE。普通构建唯一警告 **75→76**，新增旧 `DownloadPage.CancelSelectionButtonFormatted` 未使用提示：选择计数已移至独立文本，旧资源保留。IL 裁剪/AOT 唯一警告 **46→46，无增减**；对照分别见 `warning-delta.json`、`aot-trim-warning-delta.json`，不把构建成功当作原生运行时通过。

最终离线矩阵 **240 组**、296 张过程截图，20 个目录的映射与实际 culture/runtime 在 `locale-validation-summary.json`。评论列表四语言各 27 组，系列信息条中文 18/其他各 14 组，下载任务各 9 组，订阅编辑器各 5 组，文件夹各 4 组。语言为 `zh-Hans/en-US/fr-FR/ru-RU`；中文最终目录为 `comments-closed-zh-Hans/`、`series-integrated/`、`downloads-keyboard-regression/`、`subscription-final-zh-Hans/`、`folders-closed-zh-Hans/`。文件夹单元新增 Tab 契约后，下载任务模式补齐四语言键盘回归，其他三语言最终目录为 `downloads-keyboard-en-US/fr-FR/ru-RU/`，均保留长标签溢出及内部动作断言。相邻 `comment-send-regression/` 19 组、`series-viewer-regression/` 4 组通过，未重复计入矩阵。五个模式接入 Windows/Ubuntu 工作流，远程 CI 未运行。

真实 SingleImageDownloadTaskGroup 在受控 HTTP 等待期间经历三次完整 DownloadPage 创建/关闭，最终保持一次请求、未取消令牌和精确文件字节；任务状态矩阵仍使用可计数假任务。订阅测试使用真实服务与独立 SQLite，但同步 feed 固定为空；不外推为非空分页、整批 403/404 或限流重试已验收。截图抽查覆盖长译文窄窗、错误/空页、下载行、订阅编辑器及实际插画信息面板；行为由输入、请求、数据库和生命周期断言证明。

关键失败证据保留：`comments-before.log` 的旧删除回调命中新行；`series-before.log` 的上下文令牌未取消；`download-before2.log` 的窄窗字段越界、`download-matrix3.log` 的溢出命令失去上下文，以及英/俄长标签溢出；`subscription-before.log` 的卸载未取消添加；`folders-final-zh-Hans.log` 的 ListBox 默认 Once 跳过内部动作。最终专项覆盖修复。早期夹具中选择索引与前插队列、小说元数据必需字段、设置页容器命中，以及模型订阅计数的假设均按实际契约纠正，未弱化动作/取消断言；早期失败目录不作最终通过证据。

XAML 已经 XamlStyler，相关 C# 经 whitespace 格式化；结构化资源、工作流 YAML/PowerShell、文档本地链接及 `git diff --check` 通过。`verified-source-hashes.json` 固定 44 个源码/宿主/CI 文件；`static-validation.json`、`workflow-powershell-validation.json`、`inventory-comparison.json`、`cli-validation.json` 和 `final-state.json` 保存收尾结果。导航/页面/设置/首页来源清单不变，帮助文本包含全部新模式，无效模式返回 1 且不创建数据。功能提交与一次批次文档提交分开，不补写文档自身哈希。

未覆盖与下一轮起点：原生 IME、系统焦点/读屏/文件启动、触摸/DPI/GPU、Linux/macOS/移动端/Browser 和远程 CI 仍待验收。普通 Mako 引擎取消限制枚举/后续分页及响应归属，不等于中断在途 HTTP；本轮直接详情/添加/删除令牌另有断言。数据库重读不等同完整应用重启，退出确认与恢复、真实服务权限和完整账号切换仍待验收。下一批优先 P12.04：非空分页、去重阈值、403/404 单项后继续、限流状态、取消/删除与批量提交边界；具体只读入口、现有单测覆盖和隔离下载传输要求见 `next-step-review.json`。继续后台验证，不自动启用 computer use。


## 2026-11-08：正式 UI 可测试性重构（P00.03c）

本批代码与记录作为一个完整功能提交，提交映射见 Git 历史。页面契约从 `tools/Pixeval.MigrationValidation` 迁入 `src/Pixeval.Tests/Ui`，作为 36 个可发现、可筛选的 MSTest 用例执行；包含原场景组合与俄语导航回归。产品 `App` 提供初始化前的依赖组合和正式启动入口，测试仅替换 HTTP 传输、窗口更新检查并隔离数据目录。搜索模型、设置视图模型、文件缓存和链接文字装饰按应用实例创建，退出时退订全局异常处理器。`PageTestHost` 通过正式标签页操作挂载/观察页面，不再自行实现导航或释放模型；另有 5 个直接使用未派生 `TabViewContainer` 的测试覆盖启动、替换、搜索路由/取消、关闭、数据库退出、迟到登录失败和连续应用的链接渲染。组件独立挂载与模型单测仍保留其各自证明范围。

真实外壳暴露并修复了主窗口关闭未走完整释放路径、SQLite 恢复尚未结束就关闭连接、迟到登录错误访问已释放服务容器，以及跨应用复用设置/文字装饰所造成的 UI 线程绑定问题。正式导航也暴露了榜单重复初始化请求与窄内容区布局问题：保留显式刷新，避免相同榜单查询重置共享来源；修正 AdaptiveGrid 单项大于视口时的布局约束，并调整系列、小说、下载文件夹、详情和首页编辑抽屉的窄宽布局。新增网格回归。登录测试改为成功导航后重新打开账号页；预览操作重新获取真实导航后的焦点；评论列表关闭契约通过真实窗口释放，而非测试直接调用模型 Dispose。导航诊断滚动使用 ScrollViewer 实际支持的 PageDown。

`verify-m3e.ps1` 和 Windows/Ubuntu 工作流统一执行测试项目，使用 `PIXEVAL_TEST_ARTIFACTS` 将截图、HTTP 记录、文化/运行时信息和隔离数据保存在本次输出目录，TRX 关联测试附件。原工具仅保留 inventory/capture/benchmark/ui；三个后台导出入口共享异步 headless 生命周期，避免清理数据库时阻塞 UI dispatcher。原 CLI 行为分支及重复 CI 循环已删除；原生扩展 UI 用例无显式可信库时仍如实跳过。主计划和 `VALIDATION_HOST.md` 已改为产品可测试性与正式测试入口，历史日志保留原执行方式。

Windows 本地验证：完整覆盖按组执行及修复后相关复跑，去重后的 **508/508 通过、0 跳过**（原有 466 项、36 项页面契约、5 项正式外壳测试和 1 项网格回归）。`artifacts/ui-refactor-summary.json` 按测试 ID/数据行名称列出最终结果与对应 TRX；来源为 `ui-refactor-final-1/2/3/4` 与 `ui-refactor-closed-1/2`。其中 final-4 的扩展页渲染失败保留为复现证据，资源隔离修复后 closed-1 的原有测试、扩展页及外壳测试 **473/473** 通过；closed-2 的相关页面 **6/6** 通过。早期失败与中间构建不作最终通过证据。可信扩展沿用 `artifacts/m3e/2026-11-07/fixture-script-verified/fixture.json` 的固定库；未使用真实账号或用户扩展。

桌面 Debug、测试 Release、导出工具 Release 构建通过，分别见 `ui-refactor-desktop-closed-build.log`、`ui-refactor-isolation-build.log`、`ui-refactor-export-closed-build.log`。警告保存在构建日志；测试中的存储选择器夹具显式启用 Avalonia 平台接口，产品没有此 opt-in，导出工具已移除不再需要的 opt-in。`ui-refactor-tool-inventory/capture/benchmark` 均正常退出：清单保持 22 个导航入口、33 个页面、6 个设置组、19 个首页来源；导出 42 张图片与 30 个基准工作负载样本。这些基准输出用于验证导出入口，不替代历史性能比较。相关 XAML 经 XamlStyler、C# 经 whitespace 格式化，工作流 YAML/PowerShell、更新文档的本地链接及 diff whitespace 检查通过。`ui-refactor-environment.log` 和 `ui-refactor-source-hashes.json` 保存本轮环境与源码状态。

边界：应用仍有静态入口，集成测试按进程内串行运行，不声称同进程并行多应用已支持。原生 IME、系统焦点、GPU/DPI、其他操作系统和远程 CI 未在本轮运行；此前待验收的平台项目不因此变为完成。后续页面验收继续写入正式测试项目，不恢复工具中的平行 UI/生命周期实现。


## 2026-11-08：以组合驱动正式外壳，封闭测试导航替代路径

本批代码与记录按同一功能单元提交，提交映射见 Git 历史。`TabViewContainer` 改为 sealed，导航提交后发布用于观察结果的 `PageOpened` 事件。`PageTestHost` 改为普通组合对象，窗口直接承载其正式 `Shell`；移除导航 override、隐式目标关闭及自动返回。观察器只记录结果，目标页保持实际选中和存活；各场景在操作及断言之后显式调用正式关闭/选择入口。被替换的原页不允许由驱动器恢复。新架构测试禁止测试程序集定义任何 `ViewContainerBase` 派生类，新行为回归验证目标页不会被观察器自动关闭、替换页不会被错误回退。

相应页面契约已切换到组合入口；历史、系列、用户、作品来源和相关列表等关闭契约移除直接 Dispose 模型的模拟，改走 `Shell.CloseAllPages()`。独立组件或模型的 Dispose 单测保持其有限证明范围。完整回归发现下载列表删除最后一个选中项后原命令失去可用焦点，测试改从仍启用的溢出入口发送 Escape，保留键盘关闭断言；没有改写产品关闭行为或增加自动重试。`src/Pixeval.Tests/AGENTS.md` 固化日常测试约定，主计划 §3.3/§10.3 和验证入口文档改为当前工程结构，后续批次无需额外重复“重构后”提示。

Windows 本地分组执行全量测试并专项复跑，按测试 ID/数据行名称去重后 **511/511 通过、0 跳过**；包括原有 508 项、2 项组合驱动器回归和 1 项架构检查。详见 `artifacts/ui-composition-summary.json`；四组 TRX 在 `ui-composition-1/2/3/4`，下载测试修正及外壳/架构专项在 `ui-composition-closed`（9/9）。第二组的早期 Escape 失败保留为复现证据，由专项成功结果取代，不隐去失败记录。固定原生扩展仍使用此前 `fixture-script-verified/fixture.json` 指定的可信库，未访问个人账户或用户扩展。

桌面 Debug 与测试 Release 构建通过，日志为 `ui-composition-desktop-build.log`、`ui-composition-final-build.log`；构建警告保留在日志。C# whitespace 格式化、文档链接及 diff 检查通过；最终源码清单在 `ui-composition-source-hashes.json`。测试仍进程内串行；本轮不扩展原生 IME、系统焦点、GPU/DPI 或其他平台的验收结论，远程 CI 未在本地替代验证。


## 2026-11-08 无人值守迁移批次（20:13 启动）

时间：20:13:24 启动（Asia/Shanghai），本轮约 119 分钟，精确结束时间与实际时长在本批 `final-state.json` 中记录。基线 `90cdb035`，分支 `feat/material3expressive-migration`，开始时工作区干净。依 §10.3 选择已有主题、扩展、正式外壳、信息面板和下载服务契约支撑的 P13，完成五个功能单元，每个单元实现、专项验证、审查后本地提交，结束统一记账。全过程后台脚本、固定 HTTP、隔离数据与正式 App/TabViewContainer 的 headless 测试；没有使用或恢复 computer use，没有全局输入、系统剪贴板操作、真实账号写入、推送或远程发布，未启动桌面/AOT 产物。子模块、依赖、持久化格式、导航键和扩展 ABI 未改动。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 阅读布局与加载，P13.01a | `dae3ef1c` | Material 工具栏/状态栏、长标题和窄窗信息面板；分页/前后作品与右键边界；换作品清除旧正文，正文和详情失败可重试；关闭只取消阅读器等待，共享正文仍供下载使用 |
| 阅读设置，P13.03a | `5a2e0862` | 七项真实生成设置的范围/步长、键盘编辑与原 YAML 往返；窄窗编辑器保持在卡片内，跨作品保留设置页/选中页签；字体集合替换及关闭正确退订 |
| 翻译与扩展结果，P13.04a | `2deee8d0` | 四语言菜单/溢出、优先级、原译文缓存、失败重试、显式取消；禁用/移除、换作品、关闭隔离迟到结果；共享文字扩展结果槽按扩展串行，取消调用方不提前释放原生计算占用 |
| 富文本与滚动，P13.02a | `a837b396` | 原解析管线的长文、ruby/强调/粗斜体/缩进、上传与作品插图、代码复制和横纵滚动链；实际指针页码/锚点/插图导航；换页到页首，主题变化与临时导航返回保留位置 |
| 阅读动作与导出，P13.05a | `0bfb15d2` | 四语言实际收藏/私密标签、稍后看、复制/浏览器 URI；保存正文失败提示与同项重试；真实下载队列生成三种内置格式/图片，托管格式扩展优先级、禁用回退和失败清理；固定原生示例未写文件时明确判失败 |

主计划将 P13 改为实施中，增加五个局部完成项，父步骤仍未勾选。F18/F19 与验证入口文档补充真实证明范围和新测试映射。新增文案覆盖四语言 JSON 并运行 Language.tt；既有法语缺译仍按原规则回退。阅读设置仅为小说页启用 compact 样式，不改变其他设置页布局。

证据根目录：`artifacts/m3e/2026-11-08-batch-2013/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`，M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。`./scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-2013/windows-final -ExtensionFixture <固定 C++ demo DLL>` 完成桌面 Debug、测试 Release 构建，完整测试为 **525/526，1 失败、0 跳过**：俄语导航在同进程后续 App 中使用首个编辑器创建的静态可变画刷，触发跨线程访问异常。本轮所有小说用例通过。原始失败和 TRX 保留在 `windows-final/`，没有将单项重跑冒充完整通过；原生扩展 SHA256 为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。

导航缺口诊断：临时使用不可变语法画刷后，`navigation-fixed` 和 `navigation-closed` 均为 9/10，俄语保存快捷键失败；应用日志进一步定位为 AvaloniaEdit 的 `KeyBinding.TryHandle` 跨线程访问。反编译当前已安装程序集确认编辑/光标处理器缓存静态 `List<KeyBinding>`。短双 App 专项及 `navigation-pair-diagnostic` 可以通过，不能证明完整运行正确；另有窄窗命令栏的布局时序失败，全部原始记录保留。该约束来自此前未改动的导航/第三方输入实现，完整修复涉及单独的编辑器与测试隔离设计；试验性产品和测试改动已全部撤回，本批只保留五个 P13 功能提交及统一记账。详见 `navigation-validation-gap.json`。**本轮完整回归仍为 525/526，不合并试验代码下的通过结果，不宣称全量通过。**

最终 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true -o artifacts/m3e/2026-11-08-batch-2013/native-aot-final` 本地构建成功。`native-aot-header.json` 记录 EXE SHA256、x64 PE32+、CLR 头 RVA/size 均为零，8 个语言资源发布副本与源码一致；没有启动 EXE。唯一 IL 裁剪/AOT 警告与上一份本地包记录相比 **46→46，无增减**，见 `aot-trim-warning-delta.json`；构建成功不代表原生运行时或全部 UI 回归通过。

专项最终结果：`reader-errors` 21/21、`settings-final` 3/3、`translation-final` 21/21、`markdown-final` 23/23、`actions-final` 16/16，均零失败、零跳过；重复覆盖的测试不累加为新增测试数。翻译和动作分别使用 zh-Hans/en-US/fr-FR/ru-RU 数据行，设置/Markdown 覆盖实际窄宽窗口与明暗主题。TRX 关联的 UI 目录保存请求、文化/runtime、行为契约与截图。截图抽查包括俄语窄窗翻译溢出、阅读设置编辑器和富文本导航；行为结论由真实输入、请求、文件与生命周期断言提供。

关键失败保留：`reader-before`/`reader-baseline` 的旧页数/正文与加载错误，`settings-pages` 的复用图标已有父级和 `settings-narrow` 的编辑器越界，`markdown-settled` 的换页保留旧滚动位置，`actions-baseline` 的保存正文异常逃出命令。最终专项验证对应修复。早期夹具对菜单键、命令栏溢出上下文、队列前插顺序及收藏标签字段的假设按实际产品契约纠正；Markdown 指针点击等待真实平滑滚动的目标位置稳定，未绕过产品链接事件或弱化导航断言。固定 C++ 格式示例本身不写文件，原生导出用例验证明确失败与文件名，不将它当作成功导出能力。

新增 UI 契约均进入 Pixeval.Tests，由正式 App/UiTestSession、组合 PageTestHost 和未派生的 TabViewContainer 执行；导航目标先验证实际选中/存活，再显式关闭并返回。未恢复导出工具的平行 UI/生命周期实现。XAML 经 XamlStyler、相关 C# 经 whitespace 格式化，资源 JSON、生成常量、gitlink 和 27 个最终源码哈希见 `static-validation.json`；127 个文档本地链接通过检查。`validation-summary.json` 如实记录完整运行的失败和 12 个小说 UI 目录，不混合试验代码结果；代码提交与一次批次文档提交分开，不补写文档自身哈希。

未覆盖与下一轮起点：原生 IME、系统焦点/读屏/剪贴板/浏览器、保存对话框、触摸/DPI/GPU、Linux/macOS/移动端/Browser、远程 CI 及完整应用重启仍待验收；阅读设置 YAML 往返不等同完整重启。扩展没有取消 ABI，本轮文字翻译只取消等待，串行门保持至共享结果读完；不声称停止原生计算。完整系列联动、全部富文本语法组合及成功原生格式输出仍待验收。下一批优先独立处理上述正式导航/AvaloniaEdit 跨 App 线程缺口，保持真实控制与所有编辑/快捷键断言；也可继续独立的格式扩展执行中取消基线，核对迟到文件提交和任务最终状态（`next-step-export-cancellation.json` 尚未复现，不记为已确认故障）。扩展调用结束前须保持输入/输出流有效，不能简单取消等待后提前释放。继续后台验证，不自动恢复 computer use。


## 2026-11-08 无人值守迁移批次（22:15 启动，跨日收尾）

时间：约 22:15 启动（Asia/Shanghai），本轮约 130 分钟；结束时间及按该起点估算的时长见本批 `final-state.json`。因最终完整回归耗时，收尾超出目标时段；超出部分只完成这次运行与统一记账。基线 `33e8f7d9`，分支 `feat/material3expressive-migration`，开始时工作区干净。先处理上一批完整回归暴露的正式导航/AvaloniaEdit 跨 App 线程约束，再选择依赖已具备的 P14 局部功能。P14 使用已有主题、正式外壳、信息面板、设置及下载契约，未将前置阶段或整个图像阶段标记完成。全过程为后台构建、固定 HTTP、隔离数据和正式 App/TabViewContainer 的 headless 验证；没有调用 computer use、全局输入、系统剪贴板、真实账号写入、推送或远程发布，也没有启动桌面/AOT EXE。子模块、依赖、持久化格式、导航键及扩展 ABI 未改动。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 连续正式应用隔离，P00.03d | `86bed6bd` | 测试程序集复用 headless 工作线程，PerTest 保留全新的 App、服务和数据；退出等待释放，程序集结束关闭线程。语法颜色使用不可变画刷；中文/俄语/英文连续编辑、撤销、保存及真实关闭验证隔离 |
| 图像外层与详情恢复，P14.01a | `c5cb67b4` | Material 外层表面、宽窄窗信息面板；稳定页签实例；加载、错误、真实重试；拒绝错作品详情和迟到结果；空状态页数为零 |
| 页码与作品导航，P14.02a | `97fc034b` | Material 页码条、48 像素输入目标、可见键盘焦点、Home/End/方向键与边界；UIA 整数页码范围；修复切换作品后浮动按钮及溢出命令上下文 |
| 自动播放生命周期，P14.04a | `d2e1e8ca` | Sequential/Loop × CurrentWork/AllWorks、原间隔设置、暂停/恢复、单作品循环；临时离页暂停计时，返回保留播放意愿并重新计时；详情待完成不跳过，关闭终止旧计时 |
| 显示图像另存，P14.03a | `9e0f10b5` | 真正的 PNG 另存菜单；先固定显示帧字节，保留原选择器选项；错误反馈、重复执行保护；取消选择及关闭后迟到的文件/流不写入、不提示，资源仍正确释放 |

提交后复审补充：`f99c039a` 使父级禁用及自动化输入接管时取消旧拖动；`80f30d3f` 保留既有 Pixiv 应用链接前导零 ID 的数值身份，四语言通过真实导航覆盖，同时继续拒绝其他作品；`a82d7c49` 修正最终完整回归暴露的两处组件测试时序，详见下文。按 §3.2 正常追加修复，没有改写已经提交的历史。主计划只增加上述局部完成项及 P14「实施中」状态，父步骤保持未勾选。验收文档补充 F01/F20/F22 契约，宿主文档记录新方法、单工作线程与存储边界。新增文案写入四语言 JSON 并由 Language.tt 生成；法语既有缺译继续回退。

证据根目录：`artifacts/m3e/2026-11-08-batch-2215/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`，Avalonia `12.1.5`，M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。先执行 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-08-batch-2215/session-full -ExtensionFixture <固定 C++ demo DLL>`，桌面 Debug、测试 Release 构建及完整测试 **527/527，零失败、零跳过**，覆盖上一批失败的俄语导航与连续 App 编辑契约。固定原生扩展 SHA256 为 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`。

最终产品源码 `80f30d3f` 的完整回归使用同一脚本，输出为 `windows-closed/`，桌面 Debug 和测试 Release 构建成功。该次完整运行耗时约 50 分钟，结果为 **544/546，2 失败、0 跳过**。 两处原始失败分别是 `ViewerFitsPagesAndPreservesSizeAcrossSourceUpdates (True,False,True)` 在异步合成器恢复前耗尽固定十帧，以及 `ManagerPreservesDismissActionExpirationAndCapacity (False)` 在截图泵送计时器后才检查 300ms 通知的初始状态。测试改为在重新挂载后等待目标缩放（最多三秒），以及在首次渲染前观察通知初始状态；保留首帧、精确像素边界、原到期时间、关闭次数等断言。测试修复后的相邻专项 `timing-final/` **13/13，零失败、零跳过**，覆盖两个完整测试类。按测试 ID 和数据行名称取最终结果，分组覆盖为 **546/546，零未解决失败、零跳过**；产品源码在完整构建后没有变化，后续只修正上述两个测试的同步条件。 原始完整运行与最终专项分别记录，不把专项重跑冒充单次全量通过。较早的 `windows-final/` 在复审发现前导零身份回归后主动中止，由 `windows-closed/` 取代；`windows-final/aborted.json` 记录中止，不计为通过。

新图像专项证据：`identity-final/` 详情/重试/真实链接 **4/4**；`navigation-final/` 页面导航与页码组件 **7/7**；`viewer-final/` 自动播放四语言和页码组件通过，其中旧另存夹具的四项失败保留并由 `save-final/` 的 **4/4** 取代。专项中的重复测试不累加为新增数量。Reader/Navigation 覆盖 zh-Hans/en-US/fr-FR/ru-RU、Swipe/Continuous、浅深主题及宽窄窗口；AutoPlay/Save 的真实页面验证范围为 Swipe。请求取消、命令执行、PNG 解码及字节、临时导航和真实关闭均由断言证明；截图只补充视觉检查。组件 UIA/捕获测试不能替代原生读屏、触摸或系统文件对话框。

最终本地 Native AOT：`dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-08-batch-2215/aot-build -o artifacts/m3e/2026-11-08-batch-2215/native-aot-closed` 成功。`native-aot-header.json` 确认 x64 PE32+、CLR 头 RVA/size 为零，八个语言资源发布副本与源码一致；EXE SHA256 为 `E36197D08ACD69CA3CF1DE6E8EBF42A14E3C799C108096FDEF7DA2D5CE0B6972`，未启动。按警告代码和消息、去除生成 XAML 闭包编号规范化后，IL 裁剪/AOT 警告与上批为 **42→42，无增减**；历史按另一口径记录的 46 不直接混比。普通构建警告比较多出的四条诊断均能在上批日志定位，见 `warning-baseline-confirmation.json`，没有当作新增或已消除警告。

关键失败证据保留：`navigation-baseline` 的 AvaloniaEdit 静态快捷键线程归属，`image-navigation-before` 的空命令上下文；自动播放的隐藏页计时与单作品末页循环由源码和最终行为验证覆盖。早期夹具对页面焦点、弹出菜单绑定时机、固定账号及图片命中位置的假设已按实际产品输入修正；俄语错误提示遮住图像时显式操作真实关闭按钮，再执行后续菜单，不在统一 Render/导航观察器里隐式恢复页面。所有页面仍经过正式 Shell 创建、选择、临时返回和关闭，没有另写业务或生命周期实现。

修改的 XAML 经 XamlStyler，C# 经 whitespace 格式化；八个资源 JSON、五个 XAML、三个生成字符串、127 个文档本地链接、UTF-8 无 BOM、子模块未变及 `git diff --check` 通过，见 `static-validation.json`。最终源码哈希、TRX 汇总和验证归属分别见 `final-source-hashes.json`、`test-summary.json`、`validation-summary.json`。批次只在此追加一条记录，文档收尾单独提交，不补写其自身哈希。

未覆盖与下一轮起点：P14 其他动作（复制、原图、图像转换扩展及其取消/迟到结果）、下载/解码失败与重试、内层信息页签完整视觉、动画播放和大图性能仍需独立功能单元；本轮不声称 P14/P15 整体完成。原生 IME、系统焦点/读屏/剪贴板/保存对话框、触摸/DPI/GPU、Linux/macOS/移动端/Browser、远程 CI 及完整应用重启保持待验收。下一批可优先图像原图/转换动作的关闭取消和迟到通知，再补内层页签视觉；`next-step-review.json` 只记录源码线索，未复现项不算已确认故障。继续后台验证，不自动启用 computer use。


## 2026-11-09 无人值守迁移批次（00:26 启动）

时间：00:26:30 启动，约 02:15 收尾（Asia/Shanghai），实际约 109 分钟；精确结束时间见本批 `final-state.json`。基线 `a51046a4`，分支 `feat/material3expressive-migration`，开始时工作区干净。检查计划、测试工程指引、最近提交和上一批执行记录后，选择已有正式外壳、图片加载与显示帧另存基线支持的 P14 局部单元。没有升级依赖、改变子模块、持久化格式、导航键或扩展 ABI；没有调用 computer use、前台输入、系统剪贴板、真实账号写入、推送或远程发布，也未启动桌面/AOT EXE。全过程使用隔离数据与外部边界夹具，页面通过正式 App 和组合式 PageTestHost/TabViewContainer 创建、导航和关闭。

| 功能单元 / 步骤 | 本地提交 | 本轮完成范围 |
| --- | --- | --- |
| 图像转换扩展，P14.03b | `088c2617` | 转换菜单按当前活动宿主刷新并保持优先级；无效/空输出和调用失败保留显示图像并反馈错误；关闭、禁用后的旧结果不提交；扩展调用结束前保持输入输出流有效，结束后释放 |
| 图像加载与原图恢复，P14.01b/P14.03c | `ab808e28` | HTTP/解码失败显示可重试状态，停止加载反馈；重试只失效对应缓存项；原图失败保留当前帧；正式页面首次 Loaded 前关闭也释放模型并取消请求 |
| 复制与快捷键，P14.03d | `4485305c` | 剪贴板拥有独立显示帧快照；写入/刷新失败可见；Ctrl+C、Ctrl+S、Ctrl+Shift+S 共享当前模型的复制/下载/另存命令及忙状态，修复 Ctrl+S 错走复制；关闭后不追加通知/刷新，迟到读取仍有效 |
| 信息页签 Material 表面，P14.01c | `9c020e97` | 局部模板保留真正的 TabbedPage/PART_TabControl，采用 Secondary Material 页签；浅深色文字对比、窄窗滚动、48 DIP 收起入口、本地化名称；方向键切信息/评论/相关作品，折叠与临时导航保留实例和选择 |
| ugoira 播放入口，P14.04b | `a2fe9510` | 实际菜单勾选切换播放状态，菜单和浮动工具栏显示对应的播放/暂停文案；Space、工具栏与菜单同步；暂停后导航返回保持意愿，正式关闭禁用命令并释放帧 |

提交后复审发现活动转换在页面临时卸载时仍需观察宿主禁用，追加 `92f31e9f`：仅在没有活动转换时解除宿主监听，调用结束再清理；增加真实导航离页期间禁用再启用的回归，旧结果仍被丢弃。按 §3.2 正常追加修复，未改写历史。父步骤及整个 P14 仍保持未完成；主计划只增加局部完成项，验收用例只更新新增契约。验证宿主使用方式和清单未变，没有重复改写宿主文档或生成清单。

证据根目录：`artifacts/m3e/2026-11-09-batch-0026/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`、Avalonia `12.1.5`、M3E `859a69e563b2a01fc87a26255ee11c1d89959677`。最终桌面 Debug 构建见 `desktop-debug-final-build.log`（10 警告、0 错误），测试 Release 构建见 `animation-final-build.log`（202 警告、0 错误）。普通构建日志按代码/消息去重比较为 **72→71，无新增**，减少已使用的 `Misc.Pause` 未引用提示；这是本批 `image-load-final-build.log` 与最终构建的对照，不冒充未执行的全基线重建。

最终代码 `a2fe9510` 使用 `scripts/verify-m3e.ps1 -SkipBuild -OutputDirectory artifacts/m3e/2026-11-09-batch-0026/windows-final -ExtensionFixture <固定 C++ demo DLL>` 执行一次完整回归，**567/568 通过，1 失败、0 跳过**，耗时 41 分 11 秒。SkipBuild 使用上段已完成的最终构建；完整运行期间没有重建或覆盖默认测试输出。固定扩展沿用上一批可信库，SHA256 `14A85A17F7B0D3002B66EC5DE5D073038237214FDC00D2F278DD4E3523DE85D6`，来源和环境保存在 `windows-final/extension-fixture.json`、`commit.txt`、`dependencies.json`。本批新增 21 个图像 UI 数据行全部通过。唯一失败为既有 `DownloadPages` 的 `Escape closes command overflow`，发生于删除记录动作后的弹层关闭断言。保留原始失败；随后仅增加焦点/启用状态日志和失败消息，不改变输入、等待或断言条件，诊断专项 `download-focus-diagnostic/` **1/1 通过**。`download-focus-diagnostic.patch` 保存这两处诊断改动，复查后已撤回，产品源码和已提交测试保持 `a2fe9510`。该失败未稳定复现，根因未确认，不将复查通过称作修复，也不把分组结果冒充单次全量通过。下一批应针对删除后焦点、弹层关闭和指针命中时序复现此稳定性缺口。

提交前相关专项：`transform-copy` 的转换四语言 4/4 通过（同次复制基线失败）；`transform-hidden` 的扩展四语言 4/4 通过（同次动图夹具失败）。`image-load-info` 的原图四语言及相邻组件通过，但早关闭与信息页对比失败；修复后 `image-load-final` 的加载/缓存/Reader/AutoPlay **11/11** 通过。`actions-animated` 的复制四语言 4/4 通过（同次信息页/动图仍失败）；`info-animation-input` 的信息页四语言 4/4 通过（同次动图夹具失败）。最后 `animation-final` 的动图/Reader/AutoPlay **12/12** 通过。混合运行中通过的子集和整次结果明确区分，不将混合失败运行写成全通过，也不累计重复测试为新增数量；完整 TRX 清单在 `test-summary.json`。

新 UI 契约共 21 个数据行：Transform/Original/Copy/Information/Animation 各覆盖 zh-Hans/en-US/fr-FR/ru-RU，ImageLoad 在一行中覆盖 Swipe 浅色 700 与 Continuous 深色 360。前三类动作及动图按中文/法语 Swipe、英文/俄语 Continuous 分配；信息页验证 Swipe 的浅深色 1000/360 窗口。另加一项 FileCache 定向失效测试，保持无关缓存、已打开读取流及容量维护语义。截图抽查了信息页浅深色与窄窗、空相关作品和原图恢复；动图暂停由输入与绑定状态断言证明，静态截图不证明帧推进。PNG 剪贴板验证比较解码后的精确像素，另存继续比较精确输出字节。四语言资源只新增复制失败文案，并由 Language.tt 生成常量；既有缺译继续回退，不声称所有文字已翻译。

关键失败证据保留：`transform-before` 的关闭后迟到写入；`image-load-info` 的首次 Loaded 前关闭未取消图片与原信息页深色对比；`animation-before` 的菜单没有切换播放状态。信息页最初的直接 Styles 嵌套选择器不合法，在实际 Dispatcher 错误观察下修正，后续保留该观察断言。夹具方面，复制 PNG 重编码增加 sRGB 块但像素一致，故改用精确像素比较；TabControl 原生仅支持方向键，测试从当前页连续 Left 返回首项，不伪造 Home 支持；ugoira 夹具补齐离线认证及 600x600/1920x1080 两个 ZIP 地址。`copy-info-diagnostic` 的 DisplayName 过滤命中零项，未计为验证通过。全部早期失败/零测试产物保留，最终结果另列。

最终本地 Native AOT：`dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-09-batch-0026/aot-build -o artifacts/m3e/2026-11-09-batch-0026/native-aot-final` 成功，使用独立构建输出。`native-aot-header.json` 确认 x64 PE32+、CLR 头 RVA/size 均零，四个 ImageViewerPage 语言资源发布副本与源码一致；EXE SHA256 `A2A8A392D0BDB45E790474882A67D97E01174A4CB70954A4B495DF3180A03912`，未运行。14 个产品源码/资源哈希与发布前记录一致。IL 裁剪/AOT 警告对照上一批最终发布为 **42→42，无增减**，规范化口径和结果见 `aot-trim-warning-delta.json`；不把发布成功作为原生运行时证据。

修改的 XAML 经 XamlStyler，相关 C# 经 whitespace 格式化；JSON/XAML 解析、UTF-8 无 BOM、文档本地链接、子模块状态和 diff whitespace 收尾结果在 `static-validation.json`。`final-source-hashes.json`、`aot-source-comparison.json`、`validation-summary.json` 和 `final-state.json` 保存源码归属、验证范围及实际时长。只在本批结束追加这一条台账，文档单独收尾提交，不补写它自身哈希。

未覆盖与下一轮起点：P14 收藏/标签/稍后看/浏览器等动作的完整组合、GIF/WebP、动画实际帧推进与长时内存/大图性能仍待独立验收。本轮 ugoira 使用两个相同 PNG 帧验证元数据、控制和资源释放，不能证明画面帧节奏或 GPU 性能。扩展 ABI 没有取消入口，取消仅隔离旧结果，不停止已经执行的计算；本轮转换 UI 使用托管边界夹具，真实原生流 ABI 由既有固定扩展测试负责。原生 IME、系统焦点/读屏/剪贴板/保存对话框、触摸/DPI/GPU、其他平台、远程 CI 和完整应用重启保持待验收。下一批先复现上述 DownloadPages 溢出菜单稳定性缺口，再继续 P14.03 剩余作品动作的菜单/信息栏一致性及关闭边界，或建立动画帧推进专项；继续后台验证，不自动启用 computer use。

## 2026-11-09 无人值守批次：作品动作、动画帧与导出取消

实际执行约 92 分钟，北京时间 10:09–11:41；起点 `47e76380a0e5320b40f9f78e8117ef665a569d3d`，分支 `feat/material3expressive-migration`，开始工作区干净。读取计划 §3.2–3.4/10.3、测试工程指引和最近台账，先处理既有溢出菜单缺口，再完成依赖已具备的 P13/P14 局部契约。选择依据是既有正式阅读器/查看器、标签弹层、下载队列和固定扩展夹具已具备可复用的离线契约；本批沿用这些入口，未替换全局主题或窗口容器，未以局部通过放行其原生前置条件。未推送、对外发布或使用 computer use；没有启动桌面/AOT EXE，没有全局输入或系统剪贴板操作。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 普通命令栏 Escape，P02.04c | `e4978ca3` | 最后一个溢出动作禁用、焦点回到入口时，Escape 仍关闭弹层且不重复执行命令；保留上游弹层内部路由 |
| 插画作品动作，P14.03e | `b4bf4b4f` | 收藏标签弹层绑定打开时的作品；换作品、卸载及关闭取消读取并关闭弹层；在途提交保留原作品归属，不对后续页面寿命发成功通知。四语言验证信息栏收藏增删、私密标签、稍后看持久化及宽窄窗 |
| 解码动画播放，P14.04c | `0e844105` | 单图元数据下实际解码为多帧的 GIF/WebP 仍显示播放入口，禁用静态帧动作；GIF/WebP 与 ugoira 通过真实像素推进、循环、暂停、返回及关闭验证 |
| 小说/ugoira 导出取消，P13.05b/P14.03f | `cc107949`、`9da7379b` | 取消后不提交迟到输出、不转成成功或错误；保持输入流到扩展确认完成，期间禁用重试并拒绝重置/继续替换令牌；清理临时文件并允许真实下载行重试。开启覆盖时保留旧文件直到成功提交，包括再次重试/取消；非覆盖重置语义保留 |
| 固定原生样本构建 | `22e6bc40` | 样本脚本遵守仓库 `global.json` 的 `rollForward`，与正式验证脚本一致；不再强制安装一个与仓库解析结果不同的精确 SDK |
| 小说收藏弹层归属，P13.05c | `7a4fe21f` | 捕获打开弹层时的小说；切小说、换上下文、离页和正式关闭取消弹层寿命。原请求可以完成并更新原小说，但不能通知返回后的页面；关闭时取消标签读取 |

补充修复在首个导出单元提交后的复审中发现，按 §3.2 正常追加，未改写历史。父步骤与 P13/P14/P15 整体均未勾选；这里只收尾上述局部契约。

证据根目录：`artifacts/m3e/2026-11-09-batch-1008/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`、Avalonia `12.1.5`；M3E `859a69e563b2a01fc87a26255ee11c1d89959677`、AnimatedControls `7049a870151e79cfb7b69305706d69d3a5051f18`，全部子模块未变。固定 C++ 样本通过 `scripts/build-m3e-extension-fixture.ps1 -OutputDirectory artifacts/m3e/2026-11-09-batch-1008/native-fixture -Architecture x64` 从仓库固定 revision `20c900a76cb427ad1dac38ed3f64463be2fd496b` 构建；DLL SHA256 `F860A14BDF178EFACDB57AD849D1EA7741637C14E92D468AE3940AEDCB4CA440`，来源和环境见 `native-fixture/fixture.json`。

重要边界执行一次 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-09-batch-1008/windows-final -ExtensionFixture <上述固定 DLL>`，桌面 Debug 构建 14 警告/0 错误，测试 Release 构建 206 警告/0 错误；完整回归结果为 **585/586 通过，1 失败、0 跳过**，耗时 **43 分 28.553 秒**。运行的产品代码是 `cc107949`，`worktree.txt` 记录当时尚未提交的样本构建脚本修改。全量开始后发现的重试保留输出补丁使用 `--artifacts-path .../retry-build` 独立构建，默认测试程序集前后 SHA256 一致（`full-test-assembly-hashes*.json`）；没有覆盖运行中的测试输出。

最终补丁 `9da7379b` 的独立专项 `export-retry-final/` **39/39 通过、0 跳过**，包括 DownloadPages、小说动作/固定原生导出、两类导出取消和相邻下载单元测试；构建 202 警告/0 错误。该专项与全量结果分开记录，不冒充一次最终源码全量重跑。其他提交前证据：`work-actions-payload` 4/4；`export-before` 的 GIF/WebP 四行通过、小说取消两行失败；`frame-final` 31/35 通过（四个 GIF/WebP 测试尚未按真实右键打开菜单），其通过子集含 ugoira、复制/转换和渲染/动画组件；`export-preserve` 24/24。混合运行的成功子集不改写为整次通过，全部 TRX 归档在 `test-summary.json`。

失败证据保留：`overflow-before` 在入口焦点路径稳定失败 2/2，原有 `DownloadPages` 基线单次通过；因此修复的是已证实的漏路由，不宣称仅凭专项已经确定上批偶发失败的唯一根因。`work-actions-before` 四语言均暴露换作品后旧弹层仍存在；`frame-capability-before` 在保留新测试/绑定、仅还原旧动画判定时四行均缺少播放能力。`export-before` 的取消后迟到成功创建文件、迟到失败变 Error；`ugoira-export-before` 暴露晚提交及失败残留输入；`export-final` 的已有输出四行暴露提前删除（另两行动图仅缺离线缩略图夹具）；`export-retry-before` 四个已有文件用例稳定暴露重试前删除。其余早期失败包含元组 CanExecute 参数、`tags[]` 请求字段、三帧夹具数量和菜单加载时机等测试/实现调整，日志原样保留。

动画证据来自实际渲染像素采样：GIF/WebP 红绿蓝三帧，ugoira 两个不同颜色 PNG；播放观测到颜色变化及循环，暂停和导航返回后约 700ms 不推进。抽查已保存的不同颜色画面、深色窄窗私密标签弹层和取消后的真实下载行。它不证明严格帧间隔、GPU、触摸或长期内存无增长。新增页面测试仍使用正式 App、组合式 PageTestHost 和真实导航/关闭，仅外部 HTTP/存储/扩展边界替换，没有测试专用导航或手动 Dispose 模型来冒充关闭。

全量运行期间继续完成的小说收藏单元也使用独立构建输出：`novel-bookmark-before` 四语言 4/4 在换小说后弹层未关闭处失败，`novel-bookmark-final` **46/46 通过、0 跳过**，涵盖新寿命场景、小说阅读/设置/Markdown/翻译/导出取消、共享标签及插画作品动作。编译 202 警告/0 错误；真实关闭断言读取令牌取消，深色窄窗弹层截图已抽查。最终产品源码为 `7a4fe21f`；追加的重试修复和小说单元分别由上述专项验证，不宣称被较早启动的全量程序集覆盖。

收尾补充两项直接验证，随本记录提交：`export-persistence` **8/8**，从独立只读 SQLite 连接核对取消、重复取消及成功重试的状态、格式令牌与错误字段，未把内存对象检查冒充落盘；`work-links` **4/4**，验证信息栏窄窗溢出中的实际网页链接复制和浏览器 URI 在两件作品间正确切换，使用 headless 剪贴板/启动器。它们只改测试，最终产品源码仍为 `7a4fe21f`。另对该最终源码执行独立输出的桌面 Debug 构建，`desktop-debug-final-build.log` 为 14 警告/0 错误。

完整回归唯一失败是 `WorkCards` 的 `Novel-Light-1000` 场景，断言为 `A pointer click in selection mode toggles exactly once`；原始截图 `windows-final/ui/WorkCards/7a50b758fe284c92b96d7ba1d0568ab8/card-failure-Novel-Light-1000.png` 与 TRX 原样保留。`DownloadPages` 和本批新增的 18 个数据行在这次全量中全部通过。随后仅添加事件/命中/焦点/计数日志的 `work-cards-diagnostic` **1/1** 通过，覆盖原八组场景；目标场景命中 Border、ClickCount=1、选择 0→1、导航数不变。针对失败截图中标题提示的假设，`work-cards-tooltip` 单独运行 `Novel-Light-1000`，通过真实悬停等待提示打开再执行原选择点击，**1/1** 通过，不能据此确定或排除瞬态时序根因。最后的 `work-cards-sequence` 将全量中的相邻场景按 HomeSources → Spotlight → LoginLifetime → WorkCards 顺序组合运行，**4/4** 通过（4 分 17.629 秒），仍未复现；这不能覆盖全量之前的全部全局状态。三次诊断使用的补丁已保存并撤回，原卡片测试及产品卡片代码未修改；首次诊断补丁插入同名点击位置导致的编译失败也保留在日志。该问题尚未稳定复现、因果未确认，不将定向通过写成修复，也不把全量改写为通过。

最终 AOT：`dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-09-batch-1008/aot-build -o artifacts/m3e/2026-11-09-batch-1008/native-aot-final` 成功。PE 为 x64 PE32+，CLR 头 RVA/size 均为零；EXE SHA256 `ED70985FE97524DD8C4E08FB2F4B3C7AA87AC42DFEB2186DFF2EB66C93990778`，未运行。12 个变更产品源码哈希与发布输入相同，129 个发布语言 JSON 与源码一致，见 `native-aot-header.json` / `aot-source-comparison.json`。按原始代码/消息去重有 46 条 IL 裁剪/AOT 诊断，未规范化生成闭包编号；本地没有上批原始发布日志，不与历史规范化的 42 条直接比较，也不声称无新增 AOT 警告。

修改的 XAML 经 XamlStyler，C# 经 whitespace 格式化；最终编码/XAML/本地链接/子模块和 `git diff --check` 见 `static-validation.json`，源码哈希见 `final-source-hashes.json`。普通构建消息比较见 `build-warning-delta.json`；增量构建未输出的依赖警告不视为消除。批次只在此追加一条记录，其余文档只改实际状态、契约及 SDK 使用方式，不生成无变化的清单，不补写文档提交自身哈希。

剩余范围：信息栏以外作品动作的完整组合、系统浏览器/剪贴板/保存对话框、单文件图像/动画及漫画格式提供器的取消提交、完整系列联动/重启、大图与长期内存性能仍未完整验收。扩展 ABI 没有取消入口，取消只隔离结果，不能停止已经执行的计算；本批取消矩阵在提供器尚未确认完成时发起，不等同整个下载引擎的并发/故障注入验收。原生 IME、系统焦点/读屏、触摸/DPI/GPU、其他平台及远程 CI 保持待验收。下一轮先根据原始 WorkCards 附件和诊断记录调查该选择稳定性缺口，再按具体依赖选择剩余作品菜单一致性或其他格式导出边界；后者的源码起点见 `remaining-format-audit.txt`，没有把源码审计冒充已复现缺陷。继续后台验证，不自动启用 computer use。

## 2026-11-09 无人值守批次：图像导出、旋转几何与关闭回收

实际执行约 88 分钟，北京时间 12:01–13:29；起点 `142b40b6`，分支 `feat/material3expressive-migration`，开始工作区干净。读取计划 §3.2–3.4/10.3、测试工程约束及最近台账，先保留 WorkCards 原失败的诊断入口，再选择已有正式查看器、下载队列、固定格式提供器和渲染证据支持的 P12/P14/P15 局部契约。未替换全局主题或窗口容器，未推送、对外发布或使用 computer use；没有启动桌面/AOT EXE，没有全局输入和系统剪贴板操作。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 按页图像操控，P15.01a | `70aff745` | 四语言选定 Swipe/Continuous、横/纵组合的真实菜单和窄窗工具栏，验证镜像、顺逆旋转/回绕、实际四色像素、每页独立状态、导航返回及正式关闭；测试补齐，产品行为未改 |
| 单文件格式导出，P14.03g | `6ffac97b` | 静态图及 ZIP/GIF/WebP 在扩展完成后才提交最终输出、发布完成状态；取消隔离迟到成功/失败，保留旧输出，维持流寿命和重试门控；子任务停止及完成/错误回调的重入归属纳入同一单元 |
| 漫画格式导出，P14.03h | `d0859c87` | 保留全部原始页下载后逐页串行转换和原最终路径；第二页取消/错误保留已提交页及未替换旧页，不启动后续转换；重试、混合非覆盖与目标竞争有证据 |
| 旋转适应，P15.01b | `30e2e7e6` | 非方图顺逆旋转后的显式适应及带已有旋转状态的首次适应，按显示宽高求比例；实际缩放与四角标记可见性验证 |
| 动画 ZIP 错误恢复，P14.03i | `98c80e78` | 拒绝空/无效 ZIP、延迟数少/多、后续条目损坏及元数据失败；解压前登记每条流的所有权，错误后显式释放并允许更正输入重试 |
| 4K 静态图关闭回收，P15.04a | `b541bde6` | 正式 Swipe/Continuous 各五次加载、渲染及 ClosePage；页面、页面模型、单图模型、图源和解码帧共 50 个弱引用在排空渲染/GC 后均可回收；未发现需要产品修改的泄漏 |
| 重复保存的资源交接，P12.04a | `e14234af` | 格式转换中的同身份新实例等待旧调用结束及任务停止后才调度，连续替换与暂停/继续保留等待，其他身份按原并发额度继续；初始化迟到、管理器释放及监听退订有回归 |
| 旋转平移与原图锚点，P15.01c | `b53c2cd0` | Swipe 原镜像→旋转变换参与布局，四直角方向的实际拖动可达显示长轴两端，短轴无额外范围；真实原图菜单加载两倍分辨率后缩放减半，在布局取整容差内保持实际视区和可见标记位置 |

证据根目录：`artifacts/m3e/2026-11-09-batch-1201/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`、Avalonia `12.1.5`；M3E `859a69e563b2a01fc87a26255ee11c1d89959677`、AnimatedControls `7049a870151e79cfb7b69305706d69d3a5051f18`，子模块未变。复用上一批由固定 revision `20c900a76cb427ad1dac38ed3f64463be2fd496b` 构建的 C++ 样本，DLL SHA256 `F860A14BDF178EFACDB57AD849D1EA7741637C14E92D468AE3940AEDCB4CA440`，本次验证脚本重新记录哈希；未重复构建相同夹具。

提交前关键专项：`manipulation-directions` 4/4；`single-export-error-final` 25/25；`group-lifetime-adjacent` 24/24；`manga-final` 6/6；`rotated-fit-final` 31/31；`single-zip-final` 22/22；`memory-first` 2/2。这些运行有交集，不相加作为全量数量。完整 TRX（包括早期失败）见 `test-summary.json`。单图走正式任务工厂/下载管理器和真实 DownloadPage 行，漫画另经正式阅读器 Save；格式提供器为受控托管边界，输出用于验证生命周期，不证明任意真实编码器格式正确。取消/错误/重试状态从独立只读 SQLite 连接核对，不冒充完整进程重启恢复。覆盖模式重试保留旧输出，显式删除和非覆盖模式重置仍沿用原有删除语义。

失败证据保留：`single-export-before` 八行暴露提前 Completed；`group-lifetime-before` 两行暴露子任务未停止但组允许重启；`manga-before` 4 失败/1 通过，使用原漫画实现但已包含共享 ImageDownloadTask 工作区改动，不是纯起点基线；`rotated-fit-before` 四行暴露长宽未交换造成的比例错误/四角裁切。`single-zip-before` 和 `single-zip-disposal-before` 各 5 失败/1 通过，后者用最终测试程序集配对归档旧产品 DLL，分别证明延迟不匹配及第二条目异常遗留池流；结束后恢复固定产品 DLL，未回退源码。公开流池事件按 GUID 区分显式 Dispose 与终结器回收，不能据此扩大为任意 native 内存验证。

收尾包含两项测试改进：非 UI 的 DownloadManager 模型测试等待既有 SubscriptionFoldersLoadTask，再从测试线程修改队列。TCS 门闩复现初始加载与测试插入重复文件夹，证据 `manager-race-analysis.json` / `manager-race.patch`，修正后 `manager-fixed` 9/9；未改变产品任意线程并发契约。WorkCards 只在原单次点击及原断言外围记录命中、按下/抬起、Click、选择、焦点和 Tooltip；没有重试、额外延迟或削弱断言。`cards-diagnostic` 原八场景 1/1 通过，成功样本也可能在 down/up 间打开提示，不能据此确认上批偶发失败根因。

重要边界执行一次 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-09-batch-1201/windows-final -ExtensionFixture <上述固定 DLL>`：桌面 Debug 10 警告/0 错误、测试 Release 206 警告/0 错误；完整回归 **636/636 通过、0 跳过**，耗时 **46 分 53.406 秒**。输入为 `b541bde6` 及当时两个未提交的测试改进，记录在 `windows-final/worktree.txt` 和 `full-input-source-hashes.json`；本次 WorkCards 原八组场景通过，但其历史偶发根因仍未确认。后两个功能单元使用独立 `--artifacts-path` 构建，默认测试/产品程序集哈希始终相同；Download 程序集仍带 `b541bde6` 构建版本及全量开始时的时间戳。两份测试文件只做 LF→CRLF，归一化内容不变。完整差异归属见 `full-source-comparison.json`，不能把较早全量说成最终补丁的全量重跑。

完整回归运行期间的复审揭示两个相邻缺口，依 §3.2 正常追加独立单元，没有改写已提交历史。替换调度的 `replacement-diagnostic-before` 八行全部失败：静态图删除旧提供器持有的临时输入时出现 IOException，ZIP/GIF/WebP 在旧提供器未确认时已进入第二次调用。修复后 `replacement-final` **65/65**、`replacement-subscription-final` **15/15**、`replacement-lifecycle` **3/3**，三组互不重叠；验证真实 SaveCommand 连续保存、等待中的暂停/继续、独立目标先完成、最新文件和 SQLite 记录、初始化晚到及 Dispose 后不复活/退订。第一次 `replacement-before` 有两行夹具误点重试导致清理超时，保留但不作精确失败依据。该单元的资源交接证据限定为格式提供器执行期间同 DownloadTaskKey 的 QueueTask 替换。ActiveDownloaders 轮询可因取消提前退出，任务停止不等于外部原始下载器已确认停止，该路径保留待验收；移除记录后重加或不同身份同物理路径也未覆盖。

旋转平移的有效旧版对照为 `rotated-pan-correct-before`：横/纵图的 ±90° 四行失败，0°/180° 四行通过；真实拖动已进入 Interaction，但旧 extent 沿错误轴，四角不可达。仅两个查看器文件曾临时还原用于独立旧版编译，其余工作区保持；不是纯起点仓库基线。早期漏鼠标按钮状态、命中工具栏的日志仅为输入诊断，不计为产品拖动失败。修复后的 `rotated-pan-final` **57/57**，耗时 **6 分 17.195 秒**，含八个新增场景和操控、适应、关闭回收、几何/手势/渲染/Swipe、工具栏及四语言阅读器/导航/原图/转换相邻契约。保留同一 AnimatedImage、手势引擎与 Continuous 路径，实际滚动内容命中不一定是 AnimatedImage 自身。抽查两端角标及非中心原图替换前后标记位置。最终显式重新编译产品，未使用时间戳还原可能留下的旧增量输出；来源和无效早期诊断见 `rotated-pan-evidence.txt`。两个追加单元各自有独立复审与冻结源码哈希，未重复执行整次全量。

4K 样本保留正常文件缓存，避开测试驱动器持有页面的强引用；专用运行的 Swipe 第二至第五次关闭后托管存量 12,428,776→12,436,144 字节，Continuous 12,810,976→12,878,632 字节，全部五类弱引用回收。`memory-summary.json` 保存逐次采样；private bytes/working set 只是进程代理指标。这是固定静态图短周期证据，旧性能基线为另一工作负载和 runtime，未重生成 `PERFORMANCE_BASELINE.json` 或声称性能改善/预算通过。

最终产品源码为 `b53c2cd0`。独立桌面 Debug 构建 `--artifacts-path artifacts/m3e/2026-11-09-batch-1201/desktop-final-build` 通过，14 警告/0 错误。Native AOT 命令 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-09-batch-1201/aot-build -o artifacts/m3e/2026-11-09-batch-1201/native-aot-final` 成功。PE 为 x64 PE32+，CLR 头 RVA/size 均零，EXE SHA256 `B6E47F923CC4446B58D70379C3A272C927DFD2E52D660482F813C09BA1E3C5F5`，未运行。8 个变更产品源码与发布输入哈希一致，129 个发布语言 JSON 与源码一致。与上一批原始发布日志比较，IL 裁剪/AOT 警告按原始代码/消息去重 **46→46，无增减**；仅规范化 XamlClosure 编号后为 42→42，同样无增减。结果见 `native-aot-header.json`、`aot-source-comparison.json`、`aot-warning-delta.json`；发布成功不等于原生运行时验收通过，普通增量构建未重报的依赖警告也不视为消除。

修改的 XAML 经仓库 XamlStyler/根配置格式化，C# 经 whitespace 检查；XAML 解析、UTF-8 无 BOM、文档本地链接、子模块及 diff whitespace 收尾结果见 `static-validation.json`，源码/验证归属见 `final-source-hashes.json`、`validation-summary.json` 和 `final-state.json`。主计划只调整实际局部状态及 P15 进入实施中，用例只增加新契约；宿主用法、清单和旧性能基准未变。批次只追加这一条记录，文档与两项测试诊断/初始化改进集中收尾提交，不补写它自身哈希。

未覆盖：扩展 ABI 没有取消入口，只能隔离旧结果而不能强制停止在途计算；真实格式编码、原始下载的完整故障矩阵、应用重启恢复、完整作品菜单/模式组合、动画和长期内存/同条件性能仍待验收。原生 IME、系统焦点/读屏/剪贴板/浏览器/文件选择器、触摸/DPI/GPU、其他平台和远程 CI 保持待验收。下一轮继续保留 WorkCards 单次输入诊断，在有失败证据时追查选择原因；另可按具体依赖补动画长期资源寿命或下载记录移除后重加的资源交接，先复现后决定范围。父步骤及 P12/P14/P15 整体未勾选。继续后台验证，不自动启用 computer use。

## 2026-11-09 无人值守批次：下载停止交接、动画寿命与 Continuous 旋转布局

实际执行约 99 分钟，北京时间 13:41–15:20；起点 `e18e4dc5`，分支 `feat/material3expressive-migration`，开始工作区干净。读取仓库工程约束、计划 §3.2–3.4/10.3 及最近台账，选择已有正式下载/查看器入口和离线依赖支持的 P12/P15 功能单元。各单元完成实现、相关验证和审查后分别本地提交；未推送、对外发布或使用 computer use，没有启动桌面/AOT EXE 或操作全局输入、系统剪贴板。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 外部下载器停止确认，P12.04b | `12c429bf` | 暂停/取消仍等待首个终结回调，再清理临时文件、释放重试和同身份替换；重复终结、旧进度、同步异常及异常元数据隔离 |
| 动画关闭回收，P15.04b | `df15d514` | GIF/WebP/ugoira × Swipe/Continuous 各五次播放/暂停、离开返回及正式关闭；页面、模型、图像控件/源与全部解码帧弱引用回收，正常文件缓存保留；仅补测试 |
| 删除记录后的资源交接，P12.04c | `cbda6dc9` | 同身份停止屏障跨删除/清空、重加/恢复和连续替换保留；支持等待中暂停/继续，其他身份继续；清理按 key+等待实例匹配，通知重入不抹掉新映射，停止/释放解除监听 |
| 可见渐进预览退出，P15.03b | `ad499d71` | 实际显示部分 GIF 首帧后换作品/ClosePage，取消旧寿命，迟到字节不更新、不通知、不发布残缺缓存；保留新作品图像/缓存，旧预览回收且响应释放；仅补测试 |
| 动画查看器错误恢复，P15.03a | `f265d3ab` | 严格 ZIP、非空及帧/延迟数量匹配，条目读取失败释放已分配流；分文件 ugoira 原图失败保留可见帧，重试时仅清理相关缓存并恢复播放，换作品/关闭隔离迟到结果 |
| Continuous 旋转布局，P15.01d | `925b0721` | 镜像后旋转参与实际页面测量，精确直角矩阵消除 270° 浮点误差；横/纵非方图不重叠，原始大小/读数、四角可达、页码导航、独立状态、撤销及正式关闭通过 |
| Continuous 原图替换，P15.03c | `75f1ea02` | 已镜像/旋转非方图的非中心视区，经真实菜单替换同宽高比双倍源后，页面尺寸/偏移/CanvasZoom 和标记位置保持，像素倍率减半且新增细节可见；相邻页、导航及正式关闭通过；仅补测试 |

证据根目录：`artifacts/m3e/2026-11-09-batch-1341/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`、Avalonia `12.1.5`；M3E `859a69e563b2a01fc87a26255ee11c1d89959677`、AnimatedControls `7049a870151e79cfb7b69305706d69d3a5051f18`，全部子模块未变。复用 batch-1008 固定 revision `20c900a76cb427ad1dac38ed3f64463be2fd496b` 的 C++ 样本，显式提供 DLL，重核 SHA256 `F860A14BDF178EFACDB57AD849D1EA7741637C14E92D468AE3940AEDCB4CA440`，见 `native-fixture-reuse.json`。起点 Release 构建 206 警告/0 错误、选定下载寿命基线 9/9。

关键专项均无跳过：`downloader/final` 24/24；`animation-lifetime/final` 17/17；`remove-readd/final` 73/73；`progressive-lifetime/adjacent` 42/42；`viewer-archive/final` 30/30、其不重叠相邻组 37/37；`continuous-geometry` 最终 4/4、渐进组 4/4、相邻组 52/52。这些专项相互有交集，不合计冒充全量；早期独立输出的源码归属保留在各目录 summary/hash 记录，最终组合由下述一次冻结源码全量验证。正式 UI 均使用 App、组合 PageTestHost 与 sealed TabViewContainer，没有另写导航/生命周期，也没有手动 Dispose 模型冒充正式关闭。

有效旧版对照：外部下载器 7 失败/3 通过，证明提前放行、重复终结覆盖成功和旧写者持有文件时新任务启动；移除重加最初 12/12 失败；查看器归档 `before-revised` 10 失败/12 通过；Continuous `before-corrected` 4/4 失败。原始日志与 TRX 均保留：动画寿命首次六行是夹具保留已关闭 Window/Shell 的强引用，不是产品泄漏；归档早期四行用错 MediumUri/LargeUri，不算产品缺陷；Continuous 早期菜单坐标、合法末端钳位和虚拟化未预载假设均已纠正，未弱化最终像素/布局断言。外部异常元数据 getter 抛出导致停止确认挂起的问题在独立审查后纳入同一功能单元。

两个行为边界明确保留。严格 ZIP 仅影响已确认的 SingleZipFile 生产调用方，移除“无效 ZIP 当普通图像”回退；分文件原图不能把缺失帧占位后冒充完整成功。Continuous 保留交叉轴有限尺寸适配与 CanvasZoom，因此旋转后实际像素倍率可变，显式原始大小才恢复 100%，不宣称原倍率/视区中心保持。Avalonia 12.1.5 的角度换算近似常数使 270° 矩阵对角项按八位取整成为非零，触发布局分支错误；仅此模板使用精确直角矩阵，未改子模块、Swipe 或全局变换行为，分析与渲染抽查见 `continuous-geometry/review-evidence.txt` / `root-visual-review.txt`。

动画回收包含 18 次 ClosePage、6 次 CloseAllPages、6 次 Window.Close；正常压缩缓存保留，所有解码帧与页面弱引用回收。渐进用例实际收到 219 字节 GIF 的前 100 字节并显示红色首帧，离开后故意让不响应取消的读取返回剩余字节，验证绿色新作品未被覆盖。以上只证明固定样本和短周期托管寿命，进程内存是代理指标，不重生成历史性能基准，不推导长期 native/GPU 或同条件性能预算通过。下载状态使用独立只读 SQLite 核对；最终组合源码审查见 `integration-download-review.txt`，没有把组合推理冒充新增的原始下载器删除 UI 矩阵。

重要边界在干净 `925b0721` 上执行一次 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-09-batch-1341/windows-final -ExtensionFixture <上述固定 DLL>`：桌面 Debug 10 警告/0 错误，测试 Release 206 警告/0 错误；完整回归 **728/728 通过、0 跳过**，耗时 **49 分 40.144 秒**。完整输入见 `full-input-commit.txt`、`full-input-source-hashes.json`、`full-input-provenance.txt`；干净状态的空管道未生成 worktree.txt，未事后补造原始空文件。运行期间原 15 个源码输入和默认测试/运行时程序集保持相同。本次 WorkCards 原八组场景通过；历史偶发选择问题根因仍未确认，卡片产品代码和单次输入断言未改。

全量期间补齐的 `75f1ea02` 只有新测试文件，以独立 `--artifacts-path .../continuous-original/build` 构建；最终 `continuous-original/reviewed` **2/2 通过、0 跳过**，耗时 **19.926 秒**。横/纵偏移分别保持 `(200,0)` / `(0,200)`，标记质心不移，原图新增橙色细节确实呈现，显示倍率 1→0.5。早期失败来自假设离屏邻页 Visual 始终存在，改为实际虚拟面板已测量位置；审查后诊断输出也允许离屏第一页被回收，强几何断言保留。该新增测试不在较早全量程序集内，最终产品源码仍为 `925b0721`；来源见 `continuous-original/final-input-hashes.json`，默认程序集未被独立构建覆盖的比较见 `full-test-assembly-comparison.json`，未重复执行全量或无关长集合。

Native AOT 命令 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-09-batch-1341/aot-build -o artifacts/m3e/2026-11-09-batch-1341/native-aot-final` 成功。EXE 为 x64 PE32+、CLR 头 RVA/size 均零，SHA256 `EFE436A126800370EE473BAEB1F486657B6509B60376910C5699DD27DB9A3180`，未运行。6 个产品文件、9 个测试文件与冻结输入相同，129 个发布语言 JSON 与源码一致；对上一批原始日志，IL 警告按原始代码/消息去重 46→46，单独仅规范化 XamlClosure 编号后 42→42，均无增减。见 `native-aot-header.json`、`aot-source-comparison.json`、`aot-warning-delta.json`；发布不等于原生运行验收，普通增量构建未重报的依赖警告不视为消除。

XAML 经 XamlStyler、C# whitespace 检查；最终 UTF-8 无 BOM/CRLF、XAML 解析、文档链接、源码哈希、子模块和 diff 检查见 `static-validation.json`、`final-source-comparison.json`、`final-state.json`。本批仅追加此条台账，主计划和用例仅同步实际子项/契约；P12.04、P15.01/P15.03/P15.04 父项及 P12/P15 整体仍未勾选，宿主用法、清单和旧性能基准未变。

未覆盖：无取消 ABI 的外部扩展无法强制中止，也不能保证永不确认或确认后继续写入的实现安全；不同身份同物理路径、完整 manager/进程重启交接和退出、全队列故障矩阵仍待验收。Continuous 原生拖动/触控板/触摸、全部缩放/模式组合、长期动画内存与同条件性能，以及原生 IME、系统焦点/读屏/剪贴板/文件能力、DPI/GPU、其他平台和远程 CI 保持待验收。下一轮可从 P15.03 快速切页/切源中的尺寸初始化及重复源更新竞态选择完整单元；保留 WorkCards 原单次输入诊断，有失败证据时再追查，不通过重复运行推定修复。继续后台验证，不自动启用 computer use。

## 2026-11-09 无人值守批次：批量收藏、账号设置与快速翻页

实际执行约 114 分钟，北京时间 15:51–17:45；起点 `b5f01fb3`，分支 `feat/material3expressive-migration`，初始工作区干净。读取工程约束、计划 §3.2–3.4/10.3 和最近台账后，选择已有正式外壳、Material 命令/弹层、固定 HTTP 与查看器基线支持的局部功能；没有把前置阶段整体标记完成。实现、专项验证和审查按功能本地提交，结束统一记账。未推送、对外发布、使用 computer use 或启动桌面/AOT EXE。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| Swipe 快速切页，P15.03d | `f276209c` | 页码键盘连发确实打断过渡；三页不同宽高比图片乱序完成后，当前源、显示尺寸、倍率和各页旋转/镜像状态正确；在途正式关闭取消并隔离迟到图像，仅补测试 |
| 账号菜单 AI 设置，P07.03a | `9f722a54` | 账号寿命独立于头像加载，旧账号/退出/关闭的响应不回写值或忙状态；新账号可在旧请求未结束时操作，同账号令牌续期不自取消或竞争本窗口 GET |
| 批量收藏，P08.03c | `7bb9506a` | 固定作品及标签/隐私快照、重复提交门控、原确认阈值和取消焦点；换源/离页/关闭停止后续请求，跨账号及 A→B→A 隔离旧结果；按本次真实请求结果计数，已收藏条目更新失败不冒充成功 |

证据根目录 `artifacts/m3e/2026-11-09-batch-1551/`。SDK `11.0.100-rc.3.26522.148`、runtime `10.0.14`、Avalonia `12.1.5`；子模块保持起点版本。复用 batch-1008 固定 revision `20c900a76cb427ad1dac38ed3f64463be2fd496b` 的 C++ 样本，显式传入并核对 SHA256 `F860A14BDF178EFACDB57AD849D1EA7741637C14E92D468AE3940AEDCB4CA440`，见 `native-fixture-reuse.json`。

专项：快速翻页及相邻组 `rapid-pages/reviewed` 30/30；账号设置最终 `account-settings/frozen` 6/6；收藏与四语言阅读器相邻组 `bookmark/closed` 36/36，最后挂载状态隔离修正的 `bookmark/account-closed` 5/5。均无跳过，部分有交集，不相加充当全量。收藏使用插画浅色宽窗、小说深色窄窗的固定配对，不冒充全部主题/尺寸组合。正式导航/关闭均经过组合 PageTestHost 的 sealed 产品 Shell；没有替换导航或手动释放模型来证明关闭。

有效失败对照保留：收藏 `before` 2/2 失败证明重复提交；`outcome-before` 4 失败/2 通过证明已收藏条目更新失败仍计成功及旧账号结果回写可见 Entry/心形。中间版 A→B→A 两行失败后加入即时账号版本及每次挂载独立状态，审查进一步隔离正在执行的旧 observer；最终源码另经全量。账号 `before-routed` 4/4 失败；第一版修复曾在真实令牌续期时自取消，已用独立账号 CTS 修正。早期账号按钮/POST 路由，以及收藏关闭目标取自模板加载前空 SelectedPage 的失败属于夹具问题，不算产品缺陷；原始日志、输入说明和汇总均保留。

P16.02 标签关闭试验完整撤回，未提交部分修复或削弱断言。旧版 15 行为 7 失败/8 通过，暴露后台标签关闭切换活动页及 veto 前释放；使用 TabClosed 和薄适配器的最终方案仍有 3/20 行失败：移除活动项之前的后台标签会使当前内容卸载/重载。证据 `tab-closing/deferred/handoff.txt` 包含完整测试、补丁、锁定依赖及调用顺序；去除过渡动画仍能复现。关闭嵌入容器的独立两行通过，不应混入上述缺陷。后续需要针对 TabView.Avalonia/Avalonia 容器索引和选择投影处理，不能靠忽略生命周期、私有反射或测试专用导航掩盖。

在干净 `7bb9506a` 上执行一次 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-09-batch-1551/windows-final -ExtensionFixture <上述固定 DLL>`：桌面 Debug 10 警告/0 错误，测试 Release 206 警告/0 错误；完整回归 **766/767 通过、1 失败、0 跳过**，耗时 **50m 51s 438ms**。本批新增的 37 行均在此全量通过；13 个本批变更源码全部在此冻结输入内，记录见 `full-input-provenance.json` / `full-input-source-hashes.json`；运行期间默认测试 DLL/依赖哈希保持不变，独立 AOT 输出不覆盖它们。测试进程实际退出码 2、脚本退出码 1，不能记为全量通过。

WorkCards 在 Novel-Dark-1000 的原单次指针选择断言失败：点击前命中 Border，窗口未记录按下，释放及捕获对象为 PopupOverlayLayer，选中数始终为零。历史 batch-1008 已有同类症状，但旧记录缺少事件明细；本次成功场景也会打开 Tooltip，不能仅凭提示框定因，亦不能排除本轮可达改动对时序的影响。仅在 Git 忽略的 `card-capture/` 副本增加全局 PointerPressed、raw input 及 Tooltip/host 瞬时位置观察，条件编译替换单文件并使用独立输出，原点击、等待和断言未改；唯一一次 WorkCards 诊断 1/1 通过（原八场景），未复现失败。该成功样本的 Down/Up 均归属 Border，观察本身也可能影响时序，不能覆盖原全量失败或宣称修复。原源码及 137 个默认测试运行文件哈希未变，未将诊断副本提交；下一次观察入口及依赖捕获链见 `card-capture/handoff.txt`。

Native AOT 以 `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 --self-contained true --artifacts-path artifacts/m3e/2026-11-09-batch-1551/aot-build -o artifacts/m3e/2026-11-09-batch-1551/native-aot-final` 成功发布，真实退出码记录为零。EXE 为 x64 PE32+、CLR 目录 RVA/size 均零，SHA256 `2CCF7BADD5F602AF80D5FC40FE4BD1E8D9E10886200D42ADCA83BE3478F7DAD1`，未运行；9 个变更产品文件及 129 个发布语言 JSON 与源码一致。对前批原始日志，IL 警告按代码/完整消息去重 46→46、无增减，只规范化 XamlClosure 编号后 42→42、无增减。见 `native-aot-header.json`、`aot-source-comparison.json` 和 `aot-warning-delta.json`；增量构建未重报的警告不视为消除，发布不等于原生运行验收。

XAML Styler、C# whitespace、UTF-8 无 BOM/CRLF、XAML 解析、文档链接、diff 和子模块检查通过，见 `static-validation.json`、`final-source-comparison.json`、`final-state.json`。本批仅追加此条记录，主计划与用例只同步新子项/契约；宿主用法、清单和性能基准未变。P07/P08/P15 父项仍未勾选，P16.02 保持待验收。

边界：已发送的远程收藏写入不能撤回；这里验证停止后续发送及本地旧结果隔离。账号 AI 设置仍各窗口独立缓存，没有全局写入广播/串行；其 A→B→A 保护来自代码审查，未冒充额外用例。真实服务权限、原生 OAuth/IME、系统焦点/读屏/剪贴板/浏览器/文件能力、触摸/DPI/GPU、其他平台及完整性能矩阵待验收。下一轮优先依据 WorkCards 的输入派发/弹层捕获证据定位失败，保持原单次点击和断言；之后可选 P08.03 批量保存的选择快照与入队交接，或处理 P16.02 的上游容器问题。继续后台验证，不自动启用 computer use。

## 2026-11-18 协调批次：兼容 Tooltip、扩展安装与近 MAX_PATH、设置维护与批量保存/浏览器

起点 `933c47c2`（`feat/material3expressive-migration`），工作区干净（保留未跟踪 `.gradle/` 与 `build/`）。按分工实施并集成经独立审查的 6 个代码提交，未推送、对外发布、启用 computer use 或运行桌面/AOT EXE。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 扩展安装与过期跟踪，P05.03a | `85e11c84` | `ExtensionsPage` / `ExtensionService` 待选锁、离页/关窗取消与重加载隔离、单文件与 ZIP 边界、部分目录清理、固定 C++ 安装持久化及运行期过期警告/重启启动删除 |
| 用户资料令牌化，P11.01b | `960061b1` | `UserBasicInfoPresenter` 次要文本前景色迁移至 `OnSurfaceVariant` 动态资源 |
| 设置外层布局与维护，P06.01a、P06.05a | `8644337b` | `SettingsMainView` / `SettingsSubView` / `SettingsPage` 浅深宽窄导航、`SettingsSubView` 垂直分组/PageHeader 布局、重置/YAML 导出导入/历史与缓存清理、受控 `VersioningTestSeam` 更新流及 `UserBasicInfoPresenter` 主题对比度回归 |
| 批量保存与浏览器动作，P08.03d | `5bd63e04` | `WorkContainer` `SaveAll` / `OpenAllInBrowser` 选中快照、确认阈值与焦点恢复、屏蔽/不可保存跳过、离页/关闭/换源取消与账号隔离、`NovelItem` 次要文本前景色 `OnSurfaceVariant` 令牌化 |
| Overlay Tooltip 兼容规则，P01.04a | `a0391c3a` | `MaterialCompatibility.axaml` 显式设置 `ToolTip { IsHitTestVisible=False }` 消除 `OverlayLayer` Tooltip 吞点击与 `PopupOverlayLayer` 捕获丢失 |
| 近 `MAX_PATH` 原生加载兼容，P05.03a 补强 | `902b2f59` | `ExtensionService.TryLoadHostWithResult` 在 Windows 仅向 `NativeLibrary.TryLoad` 传入 `\\?\` / `\\?\UNC\` 路径以规避 `<260` 字符目录 `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR` 失败，保持 `HostLibraryPath`、`rcw.Initialize` 与卸载相对目标无前缀，并新增 254 / >260 字符回归 |

证据根目录：`artifacts/m3e/2026-11-18-batch-0005/`。SDK `11.0.100`、runtime `.NET 11.0.0`、Avalonia `12.1.6`、SkiaSharp `4.154.0`；全部 5 个子模块保持起点版本不变（AnimatedControls `28d53f4c`、AutoSettingsPage `37e66864`、Imouto `72dc21aa`、Mako `64a581bc`、M3E `859a69e5`）。使用 `./scripts/build-m3e-extension-fixture.ps1 -OutputDirectory artifacts/m3e/2026-11-18-batch-0005/native-fixture -Architecture x64` 从上游 revision `20c900a76cb427ad1dac38ed3f64463be2fd496b` 构建 x64 固定 C++ DLL `Pixeval.Extensions.CppDemo.dll`，SHA256 `6B3E30FB15A66D9F0D57F9FB5149EEECAC62FA1BC84C8A3FEFCC531B5FD642AB`（`native-fixture/fixture.json`）。

关键诊断与基线对照：基线 `Material*` 与 `PageContractTests.WorkCards` 混跑（`baseline/Pixeval.Tests_net11.0_x64.trx`）为 52/53 通过，唯一失败为 `MaterialDialogTest.LongContentAndActionsFitAndRemainOperable (True,360)` 的跨线程 `DefaultRenderLoop.Add`（`HeadlessUnitTestSession.StartNew` 与 `UiTestSession` 同进程生命周期竞争，该用例单独重跑 4/4 通过），因此最终 Run A 与 Run B 分两次独立 `Pixeval.Tests.dll` 进程执行。`WorkCards` 历史 `PopupOverlayLayer` 根因由基线 `pointer-selection-events.txt` 实证：M3E `Tooltip.axaml` 为普通 `ToolTip` 设置 `ShouldUseOverlayLayer="True"`，点击中途悬停打开 Tooltip（`tooltip=False->True`）并在 `ToolTipService.ClearTip()` 关闭浮层时将指针捕获转移至 `PopupOverlayLayer`；`a0391c3a` 未改子模块或卡片业务即消除该缺陷。修复前的首轮 Run B（70/71）在 `253`–`259` 字符产物路径下捕获 `RuntimeOutdatedNativeExtensionInstallIsTrackedAndDeletedOnRestart` 失败，进而定位 Windows `LoadLibraryExW` + `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR` 拼接依赖库超 `MAX_PATH` 导致 `NativeLibraryLoadFailed` 并由 `902b2f59` 解决。

最终集成构建与分离验证（基于 `902b2f59`，显式传入 `PIXEVAL_TEST_EXTENSION_FIXTURE`）：`Pixeval.Desktop` Debug 6 警告/0 错误（`verify/desktop-debug-build.log`），`Pixeval.Tests` Release 202 警告/0 错误（`verify/tests-release-build.log`）。
- **Run A**（`TestCategory!=UI`）：**76/76 通过、0 失败、0 跳过**（耗时 `31s 449ms`，TRX `verify/run-a/Pixeval.Tests_net11.0_x64.trx`），覆盖 `Material*`（52：含 `MaterialCompatibilityTest` 4/4）、`FloatingCommandBarTest`（2）、`ExtensionServiceTest`（1）、`NativeExtensionLifetimeTest`（1）、`ExtensionSettingsPersistenceTest`（6）、`ExtensionDateSettingTest`（1）、`NestedSettingsTest`（8）、`LegacyAppSettingsMigrationTest`（2）、`NetworkSettingsResilienceTest`（1）、`I18NResilienceTest`（1）、`UiArchitectureTests`（1）。
- **Run B**（`TestCategory=UI`）：**72/72 通过、0 失败、0 跳过**（耗时 `7m 10s 741ms`，TRX `verify/run-b/Pixeval.Tests_net11.0_x64.trx`），覆盖 `ExtensionInstallLifecycleTests`（13/13）、`WorkBatchActionsTests`（14/14）、`WorkBatchBookmarkTests`（27/27）、`SettingsMaintenanceTests`（6/6）、`ProductionShellTests`（7/7）、`PageContractTests`（5/5：`WorkCards`、`WorkSelection`、`ExtensionManagement`、`NativeExtension`、`UserDetails`）。

边界与未覆盖：本批执行定向相邻验证并同步主计划子项 `P01.04a`、`P05.03a`、`P06.01a`、`P06.05a`、`P08.03d`、`P11.01b`、`§10.1` 与验收用例表；未在此次重复整库其余测试或 Native AOT 发布。`P01.04`、`P05.03`、`P06.01`、`P06.05`、`P08.03`、`P11.01` 父项仍不勾选；原生文件选择器、资源管理器、外链浏览器、真实 GitHub/Velopack 更新安装重启、真实 Pixiv 服务与完整应用重启、IME/读屏/触摸/DPI 及其他平台继续保持待验收。


## 2026-11-18 协调批次：设置各分组编辑器（P06.02–P06.04）与外壳/窗口装饰（P16.01/P16.04）

基线 `76c882c9`（`feat/material3expressive-migration`），保留工作区原有 `M src/lib/AutoSettingsPage`（`545d6749`，未触及/未重置/未暂存）及未跟踪 `.gradle/`、`build/`、`target/`；仅按锁外归档补全原空子模块 `Imouto`（`72dc21aa`）与 `Mako`（`64a581bc` 及其嵌套 `Pixeval.Network.Maho` `38c5e086`）用于构建，四个代码提交间 `git diff HEAD~4 HEAD -- src/lib` 为空。按分工集成经独立审查的 4 个功能提交，未推送、对外发布、启用 computer use 或启动桌面/AOT EXE。

| 功能单元 / 步骤 | 本地提交 | 完成范围 |
| --- | --- | --- |
| 核心设置编辑器与屏蔽用户寿命，P06.02a、P06.04a（屏蔽用户） | `90662f6b` | `LanguageSettingsValue`、`FontSettingsValue`（移除 `.narrow` 无效 `Grid.Row` 并补充 `MinWidth="0"`/`TextTrimming`）、`StringCollectionSettingsExpander`（`Tag`）及 `BlockedUsersSettingsExpander`（`OnSurfaceVariant`、360 DIP 窄布局、`IsBusy` 防重入、`OperationContext` 卸载取消与跨账号隔离）；`SettingsCoreGroupsTests`（4/4）覆盖 `Application`/`Browsing`/`Search` 与 `NovelSettingsGroup` 持久化（`LocalGroups` 保持 6 组） |
| 网络与域名解析设置，P06.03a | `e1309d28` | `IPListInput` 迁移 M3E 令牌与紧凑 `m3:IconButton`/本地化无障碍名称并修复视觉树 `Entry.Value` 变更清理过期重复提示；`DomainFrontingSettingsExpander` 约束 360 DIP `WrapPanel` 容器宽度；`SettingsNetworkGroupTests`（4/4）覆盖浅深对比度、冷却时间/代理/`MirrorHost`/`WebCookie` 实时同步、12 组 IPv4/IPv6 解析器及 YAML/`LocalValueReset` |
| 下载宏与 MCP 设置，P06.04a | `24bb5193` | `MacroEditorColorizer` 改为 `ImmutableSolidColorBrush`；`DownloadMacroSettingsExpander` 迁移 `OnSurfaceVariant` 提示、`SurfaceContainerLowest` + `OutlineVariant` 编辑器边界、示例路径换行与本地化空白/空语法树错误提示（保留最后有效宏）；`SettingsDownloadAndMcpTests`（4/4）覆盖并发/覆盖、辅助芯片复制、内置与扩展格式登记及回退、注入假 `IPixevalMcpService` 的开关/端口/写工具/上限与异常日志 |
| 外壳侧栏与窗口装饰，P16.01a、P16.04a | `83d52116` | 保持 `TabViewContainer` `sealed` 与 `TabsView` 原关闭逻辑，迁移侧栏导航令牌/窄宽标签省略/无障碍名称/左侧滚动与 `OnWindowClosed` 取消 5 秒登录提示计时；`WindowDrawnDecorations` 新增 Light/Dark `ThemeDictionaries`、M3E 表面/边框/文字令牌与高对比关闭按钮；`ShellAndWindowDecorationsTests`（4/4）覆盖门控、长嵌套 YAML、单/中/右键打开、GC 回收、对比度、`WindowHelper` 尺寸保存及活动订阅同步关闭确认 |

证据根目录：`artifacts/m3e/2026-11-18-batch-p06-p16/`。SDK `11.0.100`、runtime `.NET 11.0.0`、Avalonia `12.1.6`；复用 `artifacts/m3e/2026-11-18-batch-0005/native-fixture/source/src/cpp/Pixeval.Extensions.Cpp.Demo/bin/x64/Release/Pixeval.Extensions.CppDemo.dll` 固定 C++ 扩展。集成构建与分离验证结果（基于 `83d52116`，保留工作区 `AutoSettingsPage` `545d6749`）：
- 构建：`Pixeval.Desktop` Debug（启用 MCP）10 警告/0 错误（`desktop-debug-build.log`）；`Pixeval.Desktop` Debug `-p:EnableMcp=false` 7 警告/0 错误（`desktop-debug-nomcp-build.log`）；`Pixeval.Tests` Release 210 警告/0 错误（`tests-release-build.log`）。
- **Run A**（`TestCategory!=UI`）：**82/82 通过、0 失败、0 跳过**（耗时 `32s 474ms`，TRX `artifacts/m3e/2026-11-18-batch-p06-p16/run-a/Pixeval.Tests_net11.0_x64.trx`），覆盖 `Material*`（52）、`FloatingCommandBarTest`（2）、`NestedSettingsTest`（8）、`LegacyAppSettingsMigrationTest`（2）、`NetworkSettingsResilienceTest`（1）、`NavigationYamlParserTest`（6）、`TabClosePlannerTest`（5）、`I18NResilienceTest`（1）、`KeyboardShortcutTest`（4）、`UiArchitectureTests`（1）。
- **Run B**（`TestCategory=UI`）：**38/38 通过、0 失败、0 跳过**（耗时 `7m 12s 770ms`，TRX `artifacts/m3e/2026-11-18-batch-p06-p16/run-b/Pixeval.Tests_net11.0_x64.trx`），覆盖 `SettingsCoreGroupsTests`（4/4）、`SettingsNetworkGroupTests`（4/4）、`SettingsDownloadAndMcpTests`（4/4）、`ShellAndWindowDecorationsTests`（4/4）、`SettingsMaintenanceTests`（6/6）、`ProductionShellTests`（7/7）、`AccountSettingsLifetimeTests`（6/6）、`UiSessionIsolationTests`（1/1）、`PageContractTests`（2/2：`NavigationEditor`、`NativeExtension`）。

边界、未覆盖与下一步：同步主计划 `P06.02a`、`P06.03a`、`P06.04a`、`P16.01a`、`P16.04a`、`§10.1` 与验收用例 `F06.1`、`F06.2`、`F23.1`、`F27.1`。`P06.02`–`P06.04` 与 `P16.01`/`P16.04` 父项仍不勾选；原生 IME、系统字体与文件选择器、真实 Pixiv/MCP/GitHub 服务与完整进程重启、系统窗口管理器拖放/标签分离与多屏 DPI 仍待人工环境验收。下一步建议：`P16.02`/`P16.03` `TabsView` 后台关闭触发活动内容重载容器审计、`P01.01`–`P01.03` 全局主题与排版资源审计，以及 `P08.05` 历史记录清空确认对话框迁移。

## 2026-11-27 至 28 日无人值守批次 · 设置清理、输入、首页、阅读器与下载

当地时间 11 月 27 日 22:37 至 28 日 00:34（Asia/Shanghai，约 117 分钟）。在 `feat/material3expressive-migration` 从 `eaccde68` 开始，核对工程指引、§3.2–3.4、最近提交及台账后，选取可由正式页面、固定数据与 headless 输入验证的单元。保留启动时已修改的主计划、`AutoSettingsPage` 工作副本（`545d6749`，gitlink `37e66864`）及未跟踪的 `.gradle/`、`build/`、`target/`。沿用启动时已有的 Imouto/Mako 归档源码。本轮无子模块提交、推送或桌面控制。

| 计划项 | 本地提交 | 实现与实测 |
| --- | --- | --- |
| P08.05 / P06.05，F25/F23 | `020228c4` | 从正式设置卡片确认清空浏览历史。默认关闭、重复点击及页面卸载均保护数据，确认后同 ID 的稍后再看记录保留。通过正式关页及 125 条历史分页验证，`history` 3/3，`history-dialog-final` 1/1。 |
| P03.04，F03 | `94ebd466` | 长令牌为删除按钮留出 24 DIP，满额仍可键盘删除。用真实鼠标释放提交命中的候选，验证否决、一次提交、左右键、焦点和读屏名称。控件 16/16，关联设置 8/8。 |
| P10.03–04，F13 | `102c329f` | 首页卡片拖动、八方向缩放在预览中进行，释放时检查所有权和布局冲突再写回。Escape 撤回，其他指针不能代为提交。Release 手势及页面契约 10/10。 |
| P06.05，F23 | `54c277d4` | 缓存逐项清理，部分失败有本地化反馈并支持重试。关闭设置页取消清理，迟到结果不污染重新打开的页面。缓存与维护 5/5。 |
| P03.02 | `aa3629fb` | `SymbolComboBox` 在替换选项集合时按实际值保留选择并刷新标签、索引，仅对有效选择变化发事件。组件 3/3，搜索参数、订阅编辑、作品流和排行在同一进程 4/4。 |
| P09.06，F12 | `513870ba` | SauceNAO 矮窗中粘贴按钮独立于滚动预览。离开期间的旧系统文件选择结果不能读取文件、替换新图或解锁新请求，嵌入搜索经实际关页释放。修前重现按钮超出 340 DIP 窗口及拾取器所有权问题，修后 5/5。 |
| P15.02–04，F21/F22 | `eea7df07` | 四次键入在窗口输入管道打断真实滑动。首次缩放期间出现新宽高比时重新适配，滚动条改变已适配视口后校正比例。复现旧值 66.67% 而应为 100%，以及旋转后 79.25% 而应为 78.25%。旋转、乱序加载、真实关闭及视口主题 21/21。俄语窄窗上下文菜单经命中检查使用图片露出的部分。 |
| P12.01–02，F16 | `bf87f3de` | 复用列表行时，旧复选框状态曾在自动滚动中清除新选区（`download-selection-trace` 调用栈）。现在通过列表选择模型勾选，删除前固定所选任务，分开报告记录移除数及本地文件清理失败的任务数。其余任务继续处理，正式关闭下载标签后原网络请求完成一次。下载页、文件夹、作品多选同进程 3/3，四语资源已核对。 |

证据根目录为 `artifacts/m3e/2026-11-27-history-input/`，各定向运行保留 TRX、离线请求和相应截图。Windows x64、SDK `11.0.100`、runtime `11.0.0`、Avalonia `12.1.6`。真实 C++ 扩展夹具来自 `20c900a7`，SHA-256 为 `CF253E4EF473015F12C8FD26B4C17972770F555A3631A43979648878EB3240E2`，见 `artifacts/m3e/2026-11-27-fixture/fixture.json`。

- 阶段完整回归在第四个功能提交 `54c277d4` 冻结默认输出，通过 `scripts/verify-m3e.ps1 -OutputDirectory artifacts/m3e/2026-11-27-verify -ExtensionFixture <fixture.json 中的 library>` 执行。Desktop Debug 构建 11 警告、0 错误，Tests Release 构建 207 警告、0 错误。完整套件 852 项，833 通过、19 失败、0 跳过。TRX 和 `commit.txt` 在 `artifacts/m3e/2026-11-27-verify/`。后续修复使用独立输出目录，保留了本次完整运行的原始结果。
- 最终功能提交 `bf87f3de` 对应的 Release 测试程序集用 `--filter "TestCategory!=UI"` 通过 **498/498**，0 跳过。完整回归包含的后续修复项分别在上表验证。程序集 PDB 的 24 个变更 C# 文件校验和与最终源码匹配，另从程序集元数据核对 T4 生成的常量（`final-source-checksums.txt`）。抽查了 SauceNAO 矮窗粘贴按钮、深色窄宽下载列表和快速翻页的最终图像。
- `dotnet publish src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Release -r win-x64 -p:PublishAot=true --self-contained` 产出最终 NativeAOT 可执行文件，PE32+ x64、123453440 字节，CLR 目录为零，SHA-256 `370b7b95edae43ea69074d276d112a77c16eb38c7f32f982295d15e787bce9b4`。四语 `SettingsMainView.json` 与 `DownloadPage.json` 共八个文件逐字节匹配源码。仍有裁剪、动态代码及两个 Win32 DirectComposition COM 入口的不可直接封送参数警告。详见 `native-aot-bf87f3de.log` 和 `native-aot-bf87f3de-verification.txt`。没有启动原生 EXE。

完整回归中的 SauceNAO 矮窗、下载删除、三条快速翻页、俄语连续阅读图片菜单和保留旋转的首次适配，已由后续提交和相应定向用例覆盖。逐失败项与分组复验的对应关系见 `full-vs-targeted.txt`。仍有以下边界：

- 窄栏与嵌套对话框各一次在渲染循环初始化时违反 Dispatcher 线程所有权。在隔离的诊断程序集内记录到 10 次线程池回调经 `FrameClock.DispatcherHop.UnsafeOnCompleted` 获取全局 `Dispatcher.UIThread`（`dispatcher-probe/dispatchers.txt`）。最终组件分组通过；跨 headless 会话的上游归属/结束顺序仍需修复。
- GIF、WebP、ugoira 在 Swipe/Continuous 的六个完整运行数据行，均在第二次关闭时报告页面、模型或显示控件仍存活，各解码帧弱引用均已释放。在独立进程组合首页手势与动画验证为 10/10，另在关闭分层编译、加入视口前置场景的诊断进程为 8/8，未触发保留条件，尚无可靠 GC 引用链。两种导航编辑器场景及顺序启动应用隔离用例的保存快捷键均未写入预期 YAML，另有法语阅读器焦点工具栏断言失败。导航编辑器单跑曾通过。最终代码另将俄语导航编辑器与顺序应用隔离放在同一新进程，两项均通过（`navigation-shared-final`）。
- 下一轮优先按照全量失败顺序缩减前置组合，捕获动画第二次关闭的强引用根，以及保存快捷键的实际焦点和路由；单独跟进动画时钟回调的 Dispatcher 归属。原生 IME、系统焦点和文件选择器、触控板/触摸、多屏 DPI、GPU、其他操作系统以及真实远端服务仍待相应环境验收。
