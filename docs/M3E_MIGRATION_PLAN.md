# Pixeval Material 3 Expressive 重构与迁移计划

> 迁移源分支：`feat/material3expressive-migration`（.NET 11 + Avalonia 12.1.6 + `src/lib/Material3Expressive.Avalonia`）。
> `feat/rust-backend` 已按目标分支的桌面工程结构接入这套 UI，沿用 Rust/UniFFI 服务、设置与数据库协议、Android Compose 前端及 ZeroI18n 的 [Fluent 资源](../src/Pixeval/messages)。
> 本文档取代此前以“全量旧交互契约 + 无人值守测试网”为核心的迁移清单，转向**清理历史包袱、从第一性原理用 M3E 原生组件重构 UI**。
> **实况审计说明**：下文 Phase 0–7 记录了首轮迁移勾选状态；经代码级实况审计，外壳与自适应导航、Fluent 控件泄漏、亮暗主题对比度、依赖解耦及持久 UI 测试清理在首轮迁移后仍有缺口。**第 6 节（Stage A – Stage E）**记录了后续修复与终验结果。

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

---

## 6. 代码实况审计与后续收口计划（Stage A – Stage E）

### 6.1 审计基准结论

- **已扎实落地**：旧版 WinUI 颜色/画刷/兼容字典已清空；主工程已切至 NuGet 包 `Shirasagi0012.Material3Expressive.Avalonia` 0.1.0；AXAML 中已无 `FluentIcons`；多数页面已接入 M3E 组件与 Token 体系；`docs/m3e/`、`tools/Pixeval.MigrationValidation/` 及 `src/Pixeval.Tests/Ui/` 已移除。
- **核心未闭环缺口**：
  1. **外壳与导航**：桌面窗口绘制装饰（`ExtendClientAreaToDecorationsHint` / `WindowDrawnDecorations`）回退，出现系统标题栏 + `TopAppBar` + `TabRow` + 内嵌 `NavigationPage`/`NovelViewerPage` 顶栏的多层叠层；缺少可展开 `WideNavigationRail` 与窄窗 `NavigationBar`；`TabRow` 缺少单标签关闭与中键关闭；并发弹窗未排队。
  2. **Fluent 控件泄漏**：`WorkFilterAutoSuggestBox` 仍用 `AutoCompleteBox`；`NovelViewerPage` 仍用 Fluent `SplitView` 与裸 `TabbedPage`；多处列表与缩略图仍用 Fluent `ListBoxItem` 选中框；`Flyout` 仍用 Fluent `FlyoutPresenter`；顶部筛选栏未统一且全项目缺少 `SegmentedButton` 二元切换。
  3. **亮暗主题缺陷与旧控件残留**：`NavigationYamlEditorColorizer` 与 `MacroEditorColorizer` 硬编码暗色系浅色画刷导致浅色模式下对比度极低；`RubyInline` 残留 `Brushes.Black` 回退；`ProgressRing.cs` 及 3 个零引用死控件（`FloatingPane.cs`、`FloatingPaneHost.cs`、`FloatingDockHost.cs`）未清理；`Controls.axaml` 与部分页面仍用 `TransparentButtonStyle` / WinUI 文本样式别名。
  4. **依赖与测试卫生**：`Pixeval.csproj` 仍引用 `AutoSettingsPage.Avalonia` 并传递拉入 `SettingsControls.Avalonia` 与 `FluentIcons.Avalonia`；`ColorScheme.Seed` 隐式依赖 `FluentTheme` 的 `SystemAccentColor`；`src/Pixeval.Tests/` 仍保留 17 个持久 Headless UI/主题/截图测试（含 §2.1 点名待删的 `ColorPickerThemeTest.cs`）与 1 个死代码测试。
- **构建前置提示**：本地工作区若未初始化嵌套子模块 `src/lib/Mako/Pixeval.Network.Maho`，编译前需先执行 `git submodule update --init --recursive`。

### 6.2 Stage A：外壳、顶栏与自适应导航重塑

- [x] **消除多层顶栏叠层**：梳理 `src/Pixeval/Views/ViewContainers/TabViewContainer.axaml(.cs)` 的 `TopAppBar`、内嵌 `NavigationPage`（`src/Pixeval/Themes/Controls.axaml`、`SettingsPage`、`DownloadFolderView`、`CommentsPage`）与 `src/Pixeval/Views/Viewers/NovelViewerPage.axaml` 顶栏职责，确保任何页面仅呈现单一清晰的顶栏层级，不出现重复标题或重复返回栏。
- [x] **补齐 M3E 自适应导航与分组语义**：桌面宽窗升级为可展开/收起的 `WideNavigationRail`（明确分离 `HeaderItems` 与底部 `FooterItems`）；窄窗增加底部 `NavigationBar` 承载高频入口并保留 `ModalNavigationDrawer`（抽屉分组头改用 M3E `LabelMedium` + `OnSurfaceVariant` + `Divider`）。
- [x] **恢复/重塑桌面窗口装饰**：在 `src/Pixeval/Utilities/WindowHelper.cs` 恢复或重设计一体化窗口装饰（`ExtendClientAreaToDecorationsHint` / `WindowDrawnDecorations` 与 `TopAppBar` 拖动/窗口按钮整合），避免原生系统标题栏与 `TopAppBar` 割裂堆叠。
- [x] **完善多标签与并发弹窗体验**：为 `TabRow` 补齐单标签关闭按钮、中键关闭与稳定的标签切换/释放生命周期（修复 `SettingsPage.axaml.cs` 在切页卸载时保存提示丢失风险）；在 `src/Pixeval/Views/ViewContainers/ViewContainerBase.Dialogs.cs` 增加串行弹窗/底表队列，防止并发触发重叠挂载。

### 6.3 Stage B：清除高可见度 Fluent 泄漏与核心交互补齐

- [x] **替换作品筛选 `AutoCompleteBox`**：用 M3E `TextField`（Outlined）+ `ExposedDropdownMenu` / M3E `ListItem` 建议弹层重写 `src/Pixeval/Views/Work/WorkFilterAutoSuggestBox.axaml(.cs)`，完整保留 `Pixeval.Filters` 语法补全与键盘交互。
- [x] **统一阅读器侧栏与页签**：重构 `src/Pixeval/Views/Viewers/NovelViewerPage.axaml(.cs)`，以 M3E `MaterialSurface` 侧栏 + `MaterialTabControlTheme` 替换 Fluent `<SplitView>` 与裸 `<TabbedPage>`（与 `IllustrationViewerInfoPane.axaml` 保持一致）。
- [x] **优化图像查看器工具栏**：在 `src/Pixeval/Views/Viewers/IllustrationViewerPage.axaml` 中当 `PageCount <= 1` 时隐藏无效的 `1..1` 页码 `Slider` 行，为页码与缩放文本补齐 M3E `Typography` Token 并精简 `HorizontalFloatingToolbar` 布局。
- [x] **消除列表 `ListBoxItem` Fluent 泄漏与双重悬停**：为 `UserView`、`SeriesView`、`SpotlightView`、`CommentView`、`GalleryList`、`ThumbnailListBox` 与 `NovelList` 提供统一的 M3E `ListBoxItem` 样式与圆角缩略图裁切；消除 `WorkView` 中 `ItemsViewListBoxStyles.axaml` 与可点击 `m3:Card` 叠加的双重 hover 状态层；为 `CommentView` 补齐虚拟化面板与 `StatusCard` 错误状态。
- [x] **规范 `FlyoutPresenter` 与标签选择器**：在 `Themes/Controls.axaml` 为 `FlyoutPresenter` 提供 M3E `SurfaceContainerHigh` + Shape Token 容器样式（或将 `BookmarkTagSelectorFlyoutHelper` 迁至 `ModalBottomSheet`），并将 `TagSelector.axaml(.cs)` 中用户新增标签改为可移除的 `InputChip`。
- [x] **升级搜索页与高级选项弹窗**：将 `src/Pixeval/Views/Search/SearchPage.axaml(.cs)` 升级为标准 `DockedSearchBar` / `SearchBarState` + `ListItem` 补全列表（完整显示标题与描述且无布局跳动），修复搜索历史双行 `SuggestionChip` 溢出，消除 `SearchOptionsSheet.axaml` 与 `ReadingSheetContent.axaml` 的底部双主按钮冲突，并统一 `IllustrationSearchOptionsPage` / `NovelSearchOptionsPage` 的下拉框拉伸与表单排版。
- [x] **统一列表顶部筛选栏**：对齐 Work / User / Series / Spotlight / History 顶栏结构（为 `SpotlightPage` 补齐刷新按钮）；对 `SimpleWorkType`、`PrivacyPolicy` 等 2–3 项切换改用 `SingleChoiceSegmentedButtonRow` / `FilterChip`；将 `EntryFilterMenu.axaml.cs` 的 `Label`/`ItemsSource`/`SelectedValue` 升级为可绑定的 Avalonia `StyledProperty`。

### 6.4 Stage C：修复亮暗主题缺陷与遗留控件/样式清零

- [x] **修复语法高亮器亮暗主题对比度**：改造 `src/Pixeval/Views/Settings/NavigationYamlEditorColorizer.cs` 与 `src/Pixeval/Views/Settings/MacroEditorColorizer.cs`，使其根据当前 `ActualThemeVariant` 或 M3E `ColorScheme` 动态选用高对比度亮/暗色画刷，解决浅色主题下文字难以辨认的问题。
- [x] **规范 Markdown 渲染与注音回退**：将 `src/Pixeval/Controls/Markdown/RubyInline.cs` 中的 `Brushes.Black` 回退替换为主题感知的 `OnSurface` 画刷；移除 `src/Pixeval/Controls/Markdown/MarkdownBox.cs` 对 `MarkdownStyleFluentTheme` 的隐式依赖，并将 `MarkdownBoxStyles.axaml` 中的字号与圆角字面量替换为 M3E `Typography` / `Shape` Token。
- [x] **替换 `ProgressRing` 并删除死控件**：用 M3E `CircularProgressIndicator`/`LoadingIndicator` + `IconButton` 改造 `src/Pixeval/Controls/TranslatableTextBlockBehavior.cs`，删除 `src/Pixeval/Controls/ProgressRing.cs` 以及零引用的 `FloatingPane.cs`、`FloatingPaneHost.cs`、`Panels/FloatingDockHost.cs`。
- [x] **清零 WinUI 样式别名与阴影残余**：替换 `WorkInfoPane.axaml`、`NovelItem.axaml`、`IconText.axaml` 中残留的 `TransparentButtonStyle`、`ControlCornerRadius` 与 `*TextBlockStyle`，随后从 `src/Pixeval/Themes/Controls.axaml` 删除这些遗留定义与硬编码 `#0C000000` 阴影梯度；完善 `AvatarImage.axaml`（使用 `Shape.Full`）与 `UserBasicInfoPresenter.axaml`（补齐 `Typography`）。
- [x] **补全反馈与下载细节**：在 `ViewContainerBase.cs` 中区分 `Snackbar` 的 Info / Success / Warning / Error 视觉反馈；清理 `DownloadItem.axaml.cs` 中的 `// todo` 错误提示占位，并按需为活跃下载任务接入 `m3:LinearWavyProgressIndicator`。

### 6.5 Stage D：解耦 `AutoSettingsPage.Avalonia` 与收敛 Fluent/图标依赖

- [x] **移除 `AutoSettingsPage.Avalonia` 依赖**：将 Pixeval 实际使用的 `ColorSettingsEntry`、`IColorSettingsEntry`、`FontSettingsEntry` 与轻量值编辑器映射/转换器抽离至本地（或 UI 无关层），从 `src/Pixeval/Pixeval.csproj` 移除 `AutoSettingsPage.Avalonia` 引用并从 `Pixeval.slnx` 清理 `SettingsControls.Avalonia`；移除 `MaterialSettingsEntry.cs` 中的旧 `SettingsEntryHelper.GetControl()` 回退，并统一字符串输入框拉伸/Outlined 样式及 `MainValue` 主开关的 `ListItem` 行结构（含 `DomainFrontingSettingsExpander.axaml`）。
- [x] **解耦 `SystemAccentColor` 与评估 `<FluentTheme />`**：将 `src/Pixeval/Themes/PixevalTheme.axaml` 中 `ColorScheme.Seed` 从 `FluentTheme` 提供的 `SystemAccentColor` 解耦（监听 `IPlatformSettings.ColorValuesChanged` 或显式维护主题强调色资源）；核验 `ColorPicker`、`AvaloniaEdit`、`SelectableTextBlock`、`HyperlinkButton` 与 `TextBox` 右键菜单的最小样式需求，能移除 `<FluentTheme />` 则彻底移除，否则明确记录保留边界。
- [x] **收敛内部图标枚举**：将 `AvaloniaHelper.PageTypeToHeaderMap`、`IconContentPage` 与 `DownloadItemViewModel.ActionButtonSymbol` 迁至 `MaterialSymbolCodepoint` / 业务领域枚举，使 `FluentIcons.Common` 严格限定于扩展 ABI、`AutoSettingsPage` 元数据与旧导航 YAML 兼容层。

### 6.6 Stage E：持久 UI 测试网清理、工程卫生与终验

- [x] **清理持久 Headless UI 测试网（兑现核心目标 #4）**：删除 `src/Pixeval.Tests/` 中全部 17 个持久 Headless UI/主题/截图测试（`ColorPickerThemeTest.cs`、`HeadlessTestSessionExtensions.cs`、`HeadlessTestSessionTest.cs`、`MaterialThemeIntegrationTest.cs`、`MaterialContentControlsTest.cs`、`MaterialMarkdownTest.cs`、`MarkdownScrollChainingTest.cs`、`WorkListBoxTest.cs`、`WorkListKeyboardTest.cs`、`ToolTipInteractionTest.cs`、`ImageViewerRenderingTest.cs`、`AddressListSettingsTest.cs`、`DateTimeOffsetSettingsValueTest.cs`、`NumberSettingsValueTest.cs`、`WorkFilterInputTest.cs`、`KeyboardShortcutTest.cs` 及 `FontFamilyHelperTest.cs` 的 headless 渲染部分）和死代码测试 `FloatingDockHostTest.cs`；保留全部纯后端、业务逻辑、布局算法及核心位图解码单元测试。
- [x] **仓库与工程卫生清理**：删除 `Directory.Build.targets` 第 25–34 行无效的 M3E 子模块版本覆写块；清理本地未跟踪的 `src/lib/FluentAvalonia/` 与空目录（`Controls/ContentDialog`、`Controls/InfoBar`、`Pixeval.Tests/Ui`）；更新 `Views/Settings/DependencyViewModel.cs` 致谢 `Shirasagi0012/Material3Expressive.Avalonia`；移除 `NovelViewerPageViewModel.cs` 无用的 `.compact` 类名与 `LoginPage.axaml.cs` 未使用变量；补齐 `Pixeval.Browser.csproj` 的 `i18n` 资源打包并核验非桌面端配置。
- [x] **最终构建、单测与一次性 Headless 验收**：初始化全部递归子模块后，确认 `Pixeval.Desktop` 的 `Debug`/`Release` 构建零错误且全部保留单元测试通过；执行一次覆盖浅/深色 × 窄/宽窗、外壳导航与多标签、作品筛选与批量栏、搜索与高级选项、图像/小说阅读器、下载及设置/语法高亮编辑器的一次性临时 Avalonia Headless 验证，验收通过后立即清理临时验证代码与产物并回填本节勾选状态。

**2026-11-29 C# 后端迁移分支终验记录**

- Desktop Debug、Desktop Release、Browser Release 均构建成功。Browser 程序集内的 149 份语言资源已与源文件逐一比对 SHA-256。
- Windows 测试启动器连接命名管道被拒后，直接运行同一次构建的 Release 测试程序。使用 Pixeval.Extensions 的锁定修订 `20c900a7` 构建原生夹具，361 项通过，0 失败，0 跳过。
- 临时 Avalonia Headless 验收覆盖 490 × 820、1100 × 820 两种窗口的浅色和深色模式，每组检查 17 个渲染状态。覆盖导航与标签切换和关闭、作品筛选与批量栏、搜索补全与两类高级表单、弹窗排队、两种阅读器及其信息面板、下载、设置、导航 YAML 和下载宏。四组绑定警告与错误均为零。已删除临时工程、截图、日志与原生夹具。

**2026-11-29 Rust 后端分支重放验收**

- Desktop Debug、Desktop Release 和 Browser Release 构建均为零错误。Browser 沿用主程序集中的 ZeroI18n 本地化，验证范围为构建。
- Windows 上通过 `dotnet test src/Pixeval.Tests/Pixeval.Tests.csproj -c Release` 运行保留的 388 项测试，全部通过，含原生扩展夹具用例。
- 一次性 Headless 检查在 490 × 820、1100 × 820 两种窗口下分别渲染浅色与深色主题，共 52 个状态，覆盖外壳多标签、宽侧栏与窄窗抽屉、作品筛选与批量栏、搜索补全与两类高级表单、插画和小说阅读器、下载、设置、导航 YAML 与下载宏。检查期间的绑定警告与错误均为零。临时测试和截图已清理。
