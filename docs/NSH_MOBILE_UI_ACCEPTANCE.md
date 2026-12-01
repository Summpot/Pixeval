# 移动端 UI 改版验收记录

本次验收对应 [移动端界面与体验改善计划](NSH_MOBILE_UI_PLAN.md)。基线为本地 `33d1f6ce382fd1335dd25d4ed1bb3327e0c10fb7`，工作分支为 `feat/nsh-mobile-ui`。原始证据保存在 `%LOCALAPPDATA%\PixevalNshValidation\evidence\ui-33d1f6ce`。下表只记录本轮已执行的检查。

| 阶段 | 状态 | 本轮证据及剩余条件 |
| --- | --- | --- |
| 0 设计系统 | 已实现，设备验收中 | Node 24/24 通过。45 个 SVG 全部映射，浅色/深色最小正文对比度为 6.00/6.89，控件为 3.20/3.13。Headless 面板取消/应用、开关和分段选择测试 1/1 通过。完整 `nsh check` 和双端浅深色像素测量待归档。 |
| 1 信息架构 | 待运行 | 首页、多 Tab 状态及双端导航几何。 |
| 2 Rust 接口 | 待运行 | 字段、旧资料缺省值、长整数 ID 及全量 Rust 测试。 |
| 3 浏览 | 待运行 | 发现、搜索、详情任务流及固定图片的实际绘制。 |
| 4 阅读与评论 | 待运行 | 漫画、小说、动图、字体及读屏任务流，悬浮控件的画布稳定性。 |
| 5 下载、工具与设置 | 待运行 | 队列、订阅、本地库、账号、编辑器及设置任务流。 |
| 6 综合门禁 | 待运行 | 静态检查、Rust 与 Headless 全量及双端视觉、几何与性能矩阵。 |

## 环境

| 模拟器 | Android | ABI | 本轮状态 |
| --- | --- | --- | --- |
| `emulator-5594` (`Pixeval_RC_26`) | API 26 | x86_64 | ADB 已核对 SDK、ABI 与开机完成状态。 |
| `emulator-5572` (`Pixeval_Perf_37_GPU`) | API 37 | x86_64 | ADB 已核对 SDK、ABI 与开机完成状态。 |

主机使用仓库锁定的 Native Shell `c02c43209181896d7925e28ff43a4e43aba0d8eb` 和 Android NDK `28.2.13676358`。模拟器界面检查均由脚本采集，测试数据及涉及的应用标识随各阶段归档。真实 Pixiv 服务、真实账号、商店分发未验证。

`phase0-environment.json` 记录 CLI 哈希及 AVD 基线，`phase0-node.log` 和 `phase0-ui-headless.log` 记录主机结果。静态扫描在 43 个旧业务页中找到 284 处裸 `Button`/`Input`，阶段 6 须完成迁移并通过全量严格检查。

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
