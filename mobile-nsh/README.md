# Pixeval Native Shell

从系统文件选择器打开 Pixeval 导出的 ZIP 或 CBZ 漫画，在缩略图列表中选页。整页阅读支持双指缩放，点「适宽」可将长图铺满屏宽。点「连续阅读」可从当前页纵向滑过多页，页码会随滚动更新。旋转屏幕保留连续阅读的位置，点「逐页阅读」可回到当前页。系统返回会回到原来的缩略图列表。本地阅读无需登录。

漫画图库可切换规则网格与瀑布流。瀑布流按图片宽高排版，只加载屏幕附近的缩略图。旋转屏幕会调整列数，并保留正在浏览的页。

阅读多页漫画时，点底部页码可打开选页面板。拖动滑块定位，或横向滑动缩略图选页，点「转到第 … 页」跳转。取消会保留当前阅读位置。

「选择小说文件」打开 Pixeval 导出的 EPUB。阅读器按书中顺序逐页加载，保留章节标题、注音、着重号、粗斜体和插图。可点击正文中的跳页链接，也可用页底按钮翻页。再次选择相同内容的 EPUB 会回到上次读到的章节和段落，改名后也可续读。进度保存在本机。

「选择 Ugoira 动图」先打开 Pixiv 的帧元数据 JSON（含 `ugoira_metadata.frames` 或顶层 `frames`），再选择对应的原始 ZIP。播放器按帧文件名与毫秒时长循环播放。可以暂停、拖动进度条逐帧定位或从头播放。元数据上限为 1 MiB，单帧上限为 400 万像素。

应用启动时即打开本机资料并恢复下载队列。进程终止时尚未完成的传输会重新请求文件，已暂停的任务保持暂停。若资料打开失败，首页会显示原因并提供重试。

点「已下载的书籍」可打开下载管理器已完成且保存在应用私有目录的 CBZ 和 EPUB。下载完成后可在书目中刷新。书目直接从磁盘读取，支持超过文件选择器 64 MiB 上限的成品。相同内容的小说通过两种入口打开时共用阅读进度。

Android 和 iOS 共用 TSX 页面，通过随 NSH 宿主静态链接的 Rust 模块读取归档。Rust 复用 `MobileRuntime` 的图片缓存并将像素交给原生视图。TSX 使用页码、宽高比和帧进度驱动界面。小说在系统 WebView 中排版，Rust 重建当前页的阅读标记，只内嵌书内声明的 JPEG、PNG 和 WebP 插图。每页图片合计上限为 6 MiB、1600 万像素，无法显示的插图在正文中标出。漫画也支持这三种图片格式，系统选择器的单文件上限为 64 MiB。

## 构建与验证

使用 Native Shell 修订 `c02c43209181896d7925e28ff43a4e43aba0d8eb` 构建的 `nsh` 和平台运行库。从本目录执行：

```sh
cargo test --locked --manifest-path native/Cargo.toml
nsh check
nsh package --target android --abi arm64-v8a
nsh package --target ios
```

Android 使用 JDK、Android SDK/NDK 和对应的 Rust 目标。x86_64 模拟器请将 ABI 改成 `x86_64`。iOS 打包需要 macOS 和 Xcode。源码方式准备 NSH 工具链的步骤见[锁定版本的安装说明](https://github.com/longbridge/nsh/blob/c02c43209181896d7925e28ff43a4e43aba0d8eb/website/docs/installation.md)。
