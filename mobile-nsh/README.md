# Pixeval Native Shell

从系统文件选择器打开 Pixeval 导出的 ZIP 或 CBZ 漫画，在缩略图列表中选页。整页阅读支持双指缩放，点「适宽」可将长图铺满屏宽，上下滑动阅读。翻页会从新页顶部开始，系统返回会回到原来的缩略图列表。本地阅读无需登录。

Android 和 iOS 共用 TSX 页面，通过随 NSH 宿主静态链接的 Rust 模块读取归档。模块复用 `MobileRuntime` 的图片缓存，JS 只接收标题、页数和页码。当前支持包含 JPEG、PNG、WebP 的归档，选择器上限为 64 MiB。

## 构建与验证

使用 Native Shell 修订 `c02c43209181896d7925e28ff43a4e43aba0d8eb` 构建的 `nsh` 和平台运行库。从本目录执行：

```sh
cargo test --locked --manifest-path native/Cargo.toml
nsh check
nsh package --target android --abi arm64-v8a
nsh package --target ios
```

Android 使用 JDK、Android SDK/NDK 和对应的 Rust 目标。x86_64 模拟器请将 ABI 改成 `x86_64`。iOS 打包需要 macOS 和 Xcode。源码方式准备 NSH 工具链的步骤见[锁定版本的安装说明](https://github.com/longbridge/nsh/blob/c02c43209181896d7925e28ff43a4e43aba0d8eb/website/docs/installation.md)。
