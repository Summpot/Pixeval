# Pixeval Material 3 Expressive 重构与迁移计划

> 迁移源分支：`feat/material3expressive-migration`（.NET 11 + Avalonia 12.1.6 + `src/lib/Material3Expressive.Avalonia`）。
> `feat/rust-backend` 已按目标分支的桌面工程结构接入这套 UI，沿用 Rust/UniFFI 服务、设置与数据库协议、Android Compose 前端及 ZeroI18n 的 [Fluent 资源](../src/Pixeval/messages)。
> 本文档取代此前以“全量旧交互契约 + 无人值守测试网”为核心的迁移清单，转向**清理历史包袱、从第一性原理用 M3E 原生组件重构 UI**。

---

## 1. 核心理念与目标（第一性原理）

1. **重构体验，而不是给 WinUI 壳子换色**
   迁移前 Pixeval 的 WinUI/Fluent 交互与布局本就不够完善，不再为了“保留旧交互细节”而妥协。直接依据 Material 3 Expressive（M3E）设计语言重新组织信息架构、导航方式、弹层反馈与页面布局。
2. **明确业务硬边界**
   只重构 UI 层，保留核心业务能力、用户数据与持久化契约：设置 YAML、SQLite 数据库、下载引擎、扩展 ABI、分支现有的原生服务与本地化资源生成机制。
3. **原生 M3E 组件优先，专用控件克制保留**
   - 优先直接使用 [Material3Expressive.Avalonia](../src/lib/Material3Expressive.Avalonia/docs/COMPONENTS.md) 提供的 57 个原生组件与完整 Token 体系（`ColorScheme`、`Surface` 层级、`Typography`、`Shape`、`AnimationScope`、`MaterialSymbols`），逐步淘汰 WinUI 笔刷别名映射与 Fluent 混搭。
   - 仅保留 M3E 无等价替代的专用组件：图像查看器缩放/手势/动图解码内核（`Single/Swipe/ContinuousImageViewer`）、高性能虚拟化面板（`AdaptiveGrid`/`Masonry`/`LinedFlow`）、`Markdown.Avalonia`、`AvaloniaEdit`、`WebView`、`ColorPicker`、`SmoothScroll`，并用 M3E 表面与容器自然包裹。
4. **一次性 Headless 验证（不保留持久 UI 测试）**
   以“可编译构建 + 核心单元测试通过 + 一次性 Avalonia Headless 验证”为准：每次 UI 重构后通过临时 headless 用例验证页面挂载、绑定、浅/深色与宽/窄窗布局渲染及基础交互，验证完成后立即清理临时用例与产物，**不在仓库中保留持久的 UI 测试网、截图基线工具或无人值守流程规范**。

---

## 2. Phase 0：已执行内容的清理计划

自基线提交 `858d96f7` 以来，分支上积累了大量过度防御性的验证工具、AI 执行台账和旧控件契约测试。在推进新 UI 重构前，先按以下清单做减法。

### 2.1 移除过度验证与 AI 流程产物

| 类别 | 目标路径 / 范围 | 清理动作 |
| --- | --- | --- |
| 文档台账 | [docs/m3e/](m3e)（`EXECUTION_LOG.md`、`ACCEPTANCE_CASES.md`、`VALIDATION_HOST.md`、`BASELINE_INVENTORY.json`、`PERFORMANCE_BASELINE.json`） | 整体删除，不再维护流水账与基线快照 |
| 验证宿主与脚本 | [tools/Pixeval.MigrationValidation/](../tools/Pixeval.MigrationValidation)、[verify-m3e.ps1](../scripts/verify-m3e.ps1)、[build-m3e-extension-fixture.ps1](../scripts/build-m3e-extension-fixture.ps1) | 整体删除（同步检查 [Pixeval.slnx](../Pixeval.slnx) 是否存在引用） |
| CI 工作流 | [build.yml](../.github/workflows/build.yml) | 移除 C++ 原生扩展 fixture 编译、`verify-m3e.ps1` 调用与 `m3e-validation-*` 产物上传，恢复标准构建与 `dotnet test` |
| 耦合旧 UI 的测试 | [src/Pixeval.Tests/AGENTS.md](../src/Pixeval.Tests/AGENTS.md)、[src/Pixeval.Tests/Ui/](../src/Pixeval.Tests/Ui)（97 个文件） | 删除整套绑定旧外壳与 WinUI 结构的 headless UI 测试（含锁死 `TabViewContainer` 结构的 `UiArchitectureTests`） |
| 旧控件契约测试 | `src/Pixeval.Tests/` 根目录新增的旧控件测试（如 `ContentDialog*Test.cs`、`CommandBarContractTest.cs`、`FloatingCommandBarTest.cs`、`ColorPickerThemeTest.cs`、`MaterialCompatibilityTest.cs`、`TokenizingBox*Test.cs` 等） | 逐项核对：绑定旧控件/兼容补丁的测试随 Phase 3–7 控件替换一并删除 |
| 产品代码测试缝隙 | [Versioning.cs](../src/Pixeval/AppManagement/Versioning.cs) 中的 `VersioningTestSeam`、[App.axaml.cs](../src/Pixeval/App.axaml.cs) 中的测试专用钩子 | 移除 `VersioningTestSeam`；审查 `App.axaml.cs`（保留 `DisposeAsync` 与异常处理器反注册等合理改进，去掉仅服务于 headless 宿主的静态入口）；解除 `TabViewContainer` 仅为测试约束加上的限制 |

### 2.2 保留已有正向成果（不误删）

- **构建与依赖对齐**：`.NET 11`、[global.json](../global.json)、Avalonia 12.1.6、`Material3Expressive.Avalonia` 以及 `Directory.Build.props` / `Directory.Build.targets` 的版本回退与构建配置。
- **非 UI 的真实底层修复与精简单元测试**：如 `DownloadManager` 取消与同身份替换修复、`ExtensionService` 原生 DLL 生命周期与长路径 `\\?\` 兼容、`FileCache`/`Streams` 修复、`IncrementalLoadingCollection` 生命周期、`ApplicationDataDirectory` 隔离及对应的核心单元测试。

### 2.3 过渡性主题桥接（随重构推进逐步清空）

以下文件属于“用 M3E Token 模拟 WinUI 笔刷名”的过渡层，重构过程中禁止新增映射，Phase 7 统一清零：
- `Colors.axaml`、`Brushes.axaml`、`MaterialResources.axaml`
- `MaterialCompatibility.axaml`、`PixevalFluentTheme.cs`
- Phase 1 已移除 `FluentAvalonia`。专用编辑器及旧输入控件所需的 Avalonia Fluent 基础模板随相应控件迁移清理。

---

## 3. M3E 组件映射与新 UI 设计方向

组件用法以 [组件全景索引](../src/lib/Material3Expressive.Avalonia/docs/COMPONENTS.md) 与 [接入指南](../src/lib/Material3Expressive.Avalonia/docs/GETTING_STARTED.md) 为准。

| UI 领域 | 目标 M3E 原生方案 | 设计调整与保留说明 |
| --- | --- | --- |
| **主题与色彩/排版** | `MaterialTheme` + `MaterialResource` + `ColorScheme` + `MaterialTokens` + `Typography` | 全面改用 `Surface`..`SurfaceContainerHighest`、`Primary`/`Secondary`/`Tertiary`、`OutlineVariant`、`OnSurface*`；窗口初始化 `AnimationScope` |
| **图标体系** | `MaterialSymbols`（`{m3:Symbol ...}` / `m3:MaterialSymbol`） | 逐步替换全项目约 93 处 `FluentIcons`；用户自定义导航 YAML 中的旧图标枚举名在加载层做兼容映射 |
| **主外壳与导航** | `Scaffold` + `NavigationRail` / `WideNavigationRail` + `NavigationBar` + `AppBar` + `TabRow` | 桌面端采用可扩展的 `NavigationRail`/`WideNavigationRail`，窄窗自适应 `NavigationBar`/`NavigationDrawer`；不再被旧 `TabView` 模板绑死 |
| **操作与工具栏** | `Button`（5 变体）、`IconButton`、`ToggleButton`、`SegmentedButton`、`SplitButton`、`ButtonGroup`、`FloatingActionButton`、`FloatingToolbar`、`Menu` | 用 `FloatingToolbar` / `FAB` / `ButtonGroup` 替换生硬的旧工具栏；保留少量 `CommandBar` 时优先使用 M3E 样式 |
| **输入与筛选** | `TextField`、`SecureTextField`、`SearchBar`、`ExposedDropdownMenu`、`ComboBox`、`NumericUpDown`、`Chip`、`Switch`、`Slider`、`DatePickerDialog` | 原生 `SearchBar` 替代 `Expander + AutoCompleteBox`；`FilterChip`/`InputChip`/`SuggestionChip` 替代 `TokenizingBox` 与 `TagSelector` |
| **容器与列表** | `Surface`、`Card`（Filled/Tonal/Elevated/Outlined）、`ListItem`、`GroupBox`、`Expander`、`Divider`、`SwipeToDismissBox` | 作品/用户/系列列表保留虚拟化面板，卡片表面与选中/悬停态改用 M3E `Card` 与状态层 |
| **弹层与反馈** | `AlertDialog`、`BottomSheet`、`Snackbar`、`Tooltip`、`Badge`、`LoadingIndicator`、`ProgressIndicator` | `AlertDialog` 替代自定义 WinUI `ContentDialog`；`BottomSheet` 承接详情/筛选/阅读设置；`Snackbar` 替代 `NotificationCard`；`LoadingIndicator`/波浪 `ProgressIndicator` 替代 `Skeleton` |
| **保留专用组件** | 图像查看器内核、虚拟化布局面板、`Markdown.Avalonia`、`AvaloniaEdit`、`WebView`、`ColorPicker`、`SmoothScroll` | 仅做 M3E 表面、圆角、描边与调色板整合，不强行重写底层行为 |

---

## 4. 分阶段实施路线

### Phase 0：清理历史验证与过渡包袱
- [x] 删除 `docs/m3e/`、`tools/Pixeval.MigrationValidation/` 及 `scripts/verify-m3e.ps1`、`scripts/build-m3e-extension-fixture.ps1`。
- [x] 精简 `.github/workflows/build.yml` 为标准构建与 `dotnet test`。
- [x] 删除 `src/Pixeval.Tests/Ui/` 与 `src/Pixeval.Tests/AGENTS.md`，移除 `VersioningTestSeam` 及仅服务于测试宿主的入侵性钩子；保留后端/底层修复及核心单元测试。
- [x] 确认 `Pixeval.Desktop` 构建与保留的单元测试全部通过。

### Phase 1：纯 M3E 主题底座与图标体系
- [x] 从 `Pixeval.csproj` 与 `PixevalTheme.axaml` 移除 `FluentAvalonia` 引用及残留样式。
- [x] 规范 `PixevalTheme.axaml` 与 `ColorScheme` 动态取色、浅深主题、字体传播与 `AnimationScope` 初始化。
- [x] 建立 `FluentIcons` → `MaterialSymbols` 的图标替换清单与导航 YAML 旧图标枚举兼容映射，先完成公共控件与主导航图标切换。

图标替换范围：

| 入口 | 替换位置 |
| --- | --- |
| 导航 YAML、页签、共用图标控件 | [MaterialIconMap.cs](../src/Pixeval/Utilities/MaterialIconMap.cs) 集中映射旧枚举。导航接受 Material 名称；旧名称没有对应图形时显示页面或文件夹的默认图标，格式化时保留原名。 |
| 弹层、通知、工具栏 | Phase 3 替换控件时移除旧图标样式与转换器。 |
| 首页、筛选栏、作品卡片 | Phase 4 替换页面内联图标和卡片来源标识。 |
| 图像、小说、详情页 | Phase 5 替换阅读操作及上下文菜单图标。 |
| 下载、设置、扩展 | Phase 6 替换操作图标；扩展提供的枚举只在显示边界转换。 |

### Phase 2：应用外壳、导航与窗口重塑
- [x] 使用 `Scaffold` + `NavigationRail`/`WideNavigationRail`（窄窗自适应 `NavigationBar`/`NavigationDrawer`）+ `AppBar` 重构主框架。
- [x] 重新设计多标签体验：评估以 M3E `TabRow` 构建轻量标签栏（或对 `TabsView` 做彻底的 M3E 表面与交互简化），重构账号菜单与 `WindowDrawnDecorations`。
- [x] 走通全部注册页面在新外壳中的导航、返回与窗口生命周期。一次性 Headless 检查覆盖 22 个 YAML 目的地的登录门控和页面挂载、宽窗导航轨与窄窗抽屉、嵌套返回、标签移窗、跨窗口菜单同步及最后一个窗口关闭。

### Phase 3：通用弹层、反馈与共享控件库重构
- [x] 用基于 `AlertDialog` / `BottomSheet` 的异步弹窗服务替代自定义 `ContentDialog`。
- [x] 用 `Snackbar` 与 M3E 内联提示卡片替代 `NotificationCard` 与 `InfoBar`。
- [x] 用 `LoadingIndicator` / `ProgressIndicator` 与统一空/错状态组件替代 `Skeleton` 与旧 `ViewerStateOverlay`。
- [x] 重构 `PixevalBadge`、`HeartButton`/`WaveProgressHeart`、`IPBox` 等常用控件，用 `Chip` 族替换 `TokenizingBox` 与 `TagSelector`，清理冗余 `Controls/` 文件与对应旧测试。

### Phase 4：核心浏览与发现体验（首页、搜索、列表与卡片）
- [x] **首页**：用 M3E `Card`、Expressive 预览布局及 `BottomSheet`/`AlertDialog` 参数编辑器重构首页与卡片编辑体验。
- [x] **搜索**：用原生 `SearchBar` + `SuggestionChip`/`FilterChip` + `BottomSheet`/`TabRow` 重构搜索首页、插画/小说高级选项与 SauceNao 搜图入口。
- [x] **列表、卡片与历史**：统一作品/用户/系列/特辑/历史页顶部筛选栏（`SegmentedButton`/`FilterChip`/`ExposedDropdownMenu`），重构卡片视觉与选中态，多选批量操作改用 `FloatingToolbar`；保留底层虚拟化面板。

### Phase 5：沉浸式消费体验（图像查看器、小说阅读器、详情与评论）
- [x] **图像查看器**：保留 `Single/Swipe/ContinuousImageViewer` 缩放/手势/动图内核，用 M3E `FloatingToolbar`、`Slider`、`BottomSheet`/侧边 `Surface` 重构控制条、页码预览与信息面板。
- [x] **小说阅读器**：用 `AppBar`/`FloatingToolbar` + `BottomSheet`（排版设置、翻译与导出）重构阅读页，`MarkdownBox` 适配 M3E 表面与字体 Token。
- [x] **用户、系列与评论详情**：用 M3E 资料头、`TabRow`、`ListItem`、`Card` 与 `TextField` 回复栏重构详情及评论页。

### Phase 6：系统与工具页面（登录、下载、设置、扩展、关于/帮助）
- [x] **登录页**：M3E 居中 `Card` + `SecureTextField` + 已保存账号 `ListItem` + WebView OAuth 弹窗。
- [x] **下载与订阅**：`ListItem` + 线性/波浪 `ProgressIndicator` + `FilterChip` 状态筛选 + `FloatingToolbar` 批量操作。
- [x] **设置、扩展、关于与帮助**：以 `ListItem`、`GroupBox`、`Expander`、`Switch`、`SegmentedButton` 统一设置页面视觉（与 `AutoSettingsPage` 整合或改用 M3E 模板），重构扩展管理、关于/帮助页；YAML 导航与下载宏编辑器保留 `AvaloniaEdit` 并套用 M3E 边框与表面。
  - [x] 导航 YAML 与下载宏编辑器的 M3E 表面、操作与引用列表。
  - [x] 关于与帮助页的内容分组、许可证、帮助章节与 MCP 工具说明。
  - [x] 扩展管理页的动作菜单、启用开关、优先级和卸载状态。
  - [x] 设置首页的分组导航、更新、反馈、备份与维护操作。
  - [x] AutoSettingsPage 设置项与专用编辑器接入 M3E，保留值绑定、主开关联动和扩展设置。

### Phase 7：旧资源清零与收尾验收
- [x] 移除 `Themes/Colors.axaml`、`Themes/Brushes.axaml`、`Themes/MaterialResources.axaml`、`Themes/MaterialCompatibility.axaml`、`Themes/PixevalFluentTheme.cs` 及所有零引用的旧控件/图标包（如 `FluentIcons`、`TabView.Avalonia` 若已替换）。
  - [x] 删除旧颜色、画刷与 MaterialResources 三份字典，将页面、阅读组件和浮层直接接到 M3E 色彩角色。
  - [x] 移除 MaterialCompatibility、PixevalFluentTheme、旧 CommandBar 与无引用的选择器、浮窗和翻页控件。
  - [x] 剩余菜单图标使用 MaterialSymbols，删除未引用的 FluentAvalonia 工程。FluentIcons.Common 仍用于扩展、设置和旧导航图标的枚举，AutoSettingsPage 仍间接依赖 FluentIcons.Avalonia。
- [x] 已切换到 NuGet 包 `Shirasagi0012.Material3Expressive.Avalonia` 0.1.0。发布提交 `d5db6b14` 相比固定子模块 `859a69e5` 仅更新包版本，保留子模块供查阅组件文档。
- [x] 执行 `Debug`/`Release` 构建、全部保留单元测试，并通过一次性 headless 验证检查浅/深色、窄/宽窗及核心浏览/阅读/下载页面渲染与基础交互（验证完成后清理临时代码与产物，不提交持久 UI 测试）。
  - 迁移源分支的桌面 Debug 与 Release 构建均为零错误。测试启动器连接本机命名管道时被拒绝，直接运行同一 Release 测试程序集，420 项通过，0 项失败，2 项因缺少可选原生扩展夹具跳过。
  - 源分支在 490 和 1100 两种窗口宽度下分别验证了浅色与深色渲染，以及浏览筛选、图集翻页与缩略图、小说排版设置、下载筛选与批量工具栏。已清理一次性验证工程。
  - Rust 分支重放了源分支的 41 个提交。桌面 Debug 和 Release 构建均为零错误，Release 测试通过 475 项，两项因缺少可选扩展夹具跳过。下载 crate 的 26 项单元测试全部通过。在 490 和 1100 两种宽度下分别用浅色与深色主题渲染登录、搜索、设置和下载页，并验证下载进度在切换语言后刷新。

---

## 5. 开发与验证约定

- **规范参考**：遵循项目代码风格、[Fluent 资源](../src/Pixeval/messages) 与 [ZeroI18n 生成配置](../src/Pixeval/Pixeval.csproj)，保持 AOT 与 `CompiledBindings` 兼容。
- **一次性 Headless 验证原则**：验证新 UI 时临时使用 Avalonia Headless 检查页面挂载、无绑定/运行时异常、浅/深色与宽/窄窗布局渲染及关键交互（必要时在临时目录输出渲染图自检）；确认通过后立即删除临时验证代码与产物，不向仓库提交持久 UI 测试或截图基线。
- **常用验证命令**：
  ```powershell
  dotnet build src/Pixeval.Desktop/Pixeval.Desktop.csproj -c Debug
  dotnet test src/Pixeval.Tests/Pixeval.Tests.csproj -c Release
  ```
