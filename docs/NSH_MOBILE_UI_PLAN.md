# Pixeval Native Shell 移动端界面与体验改善计划

本文档针对 [NSH_MOBILE_PLAN.md](NSH_MOBILE_PLAN.md) 与 [NSH_MOBILE_ACCEPTANCE.md](NSH_MOBILE_ACCEPTANCE.md) 落地后暴露的界面、信息架构与交互体验问题，制定一套分阶段、可验证的全面重塑计划。

**验证范围约束**：本计划**不包含任何真机运行验证，也不包含任何人工操作或人工看图评审环节**。全部视觉层级、几何边界、对比度、图文渲染、交互链路与性能指标均由主机静态检查、Rust / NSH Headless 测试及 Android x86_64 模拟器自动化脚本程序化判定。

---

## 一、背景与现状根因诊断

当前 `mobile-nsh` 已打通 F01–F18 的核心业务逻辑、多账号隔离、下载恢复与四语本地化，但整体观感仍停留在“可点击的功能测试桩”阶段，存在四类结构性根因：

1. **直接裸用无样式 Headless 原语**
   - `nsh/base` 的 `Button`、`Input`、`MenuButton`、`Select`、`Sheet`、`Checkbox` 均为无样式基础原语，没有默认背景、边框、圆角、内边距或表面层级。
   - 现有 `.tsx` 页面普遍直接堆砌 `<Button class="min-h-11 justify-center">`，缺少统一的表面层级（页面底色 / 卡片表面 / 输入框表面）、按压态/禁用态反馈与矢量图标体系（仅用纯文字与 `↕` / `☑` 字符），导致整屏呈现“灰白底上飘黑字”。
2. **首页信息架构（IA）与导航范式失真**
   - [App.tsx](../mobile-nsh/App.tsx) 的 `Library()` 将首页当作 25+ 个调试/工具入口的纵向按钮堆（本地文件选择器、缓存、API 设置、屏蔽作者全部挤在首页），且缺乏分区与卡片层次。
   - [navigation.tsx](../mobile-nsh/navigation.tsx) 的底栏没有水平留白、顶部分割线、表面底色、图标与选中态，导致窄屏下首尾项（如「推荐」「更多」）贴边裁切；同时点击底栏通过 `nav.push` 不断压栈，而非真正的多 Tab 顶层外壳。
3. **核心业务页丢弃图片与元数据，且缺少移动端原生交互**
   - **详情页无图**：[routes.rs](../mobile-nsh/native/src/routes.rs) 的 `LinkDetail` 丢弃了封面 URL、作者头像、页数/动图标识、收藏数、发布时间与简介，导致 [pixiv-links.tsx](../mobile-nsh/pixiv-links.tsx) 满屏只有 `ID · ...` 与纵向按钮（每个 `#tag` 独占一行）。
   - **作品流缺少触控浏览习惯**：[discovery.tsx](../mobile-nsh/discovery.tsx) 顶部堆满多排下拉框、底部强制手动点击「刷新 / 下一页」；[work-grid.tsx](../mobile-nsh/work-grid.tsx) 卡片缺少圆角裁剪、占位底色、多页/GIF/收藏角标，多选态直接拼接 `"☑ "` 字符串。
   - **阅读器、筛选、下载与设置缺少现代移动控件**：阅读器工具栏在常规布局流中挤压画布导致显隐跳动；复杂筛选直接展开多屏表单未收进底部抽屉；下载队列缺少 `Progress` 进度条与状态徽章；设置页使用双按钮替代 `Switch` 开关。
4. **现有自动验收只检“节点文本存在”，未检“视觉与几何质量”**
   - 现有测试仅检查无障碍文本是否存在并可点击，无法拦截按钮透明无边框、底栏贴边裁切、首页入口堆砌或画面空白等视觉回归。

---

## 二、总体目标与硬性原则

1. **复用底层，重塑表现**：完整保留现有 Rust 业务核心、多账号隔离、下载恢复、SAF/相册导出与四语资源框架；集中改造设计系统、信息架构、Rust 界面数据补全、TSX 页面与自动化视觉门禁。
2. **用足 NSH 原生能力**：充分利用 [nsh.json](../mobile-nsh/nsh.json) 的 shadcn/ui 主题令牌、`*.svg` 矢量图标与 `tintColor`、`nsh/base` 的 `Sheet` / `Tabs` / `Switch` / `Progress` / `Avatar` / `Select` / `Slider`，以及 `boxShadow` / `elevation` / `backdropFilter` / `Haptics`。
3. **零真机、零人工验收**：所有阶段退出条件均为本地主机命令与 Android x86_64 AVD（API 26 / API 37）全自动脚本，严禁在计划或验收记录中引入“人工目视确认”或“真机测试”前置条件。
4. **同步保持四语与测试契约**：所有新增或调整的 UI 文案必须同步补齐 `mobile-nsh/locales/*.json`（`zh` / `en` / `fr` / `ru`），并维护关键 `testID` 与语义化 `accessibilityLabel`。

---

## 三、分阶段详细实施清单

### Phase 0：设计系统、主题令牌与共享 UI 组件库

**目标**：建立统一的视觉规范、主题色彩层级、矢量图标与可复用控件库，消灭业务页面中的裸原语调用。

1. **完善主题令牌体系**
   - 更新 [nsh.json](../mobile-nsh/nsh.json)：补全浅色与深色模式的 `"theme"` 令牌（`background`、`foreground`、`card`、`card-foreground`、`secondary`、`secondary-foreground`、`muted`、`muted-foreground`、`accent`、`accent-foreground`、`border`、`input`、`primary`、`primary-foreground`、`destructive`、`radius`），保证在 API 26–30 及非动态取色环境下也有明确的页面/卡片/输入层级反差。
   - 升级 [PixevalAppearance.java](../mobile-nsh/android/src/PixevalAppearance.java) 与 [system-theme.ts](../mobile-nsh/system-theme.ts)：Android 12+ 除 `system_accent1_*` 外，同步采集 `system_neutral1_*` / `system_neutral2_*`，动态映射 `background`、`card`、`muted`、`border` 等表面令牌。
2. **建立矢量图标体系**
   - 新增 `mobile-nsh/assets/icons/*.svg`（约 35–45 个 24×24 统一描边风格单色 SVG，覆盖导航 Tab、发现、搜索、筛选、详情操作、阅读器控制、下载状态、设置、编辑排序与返回/关闭）。
   - 新增 `mobile-nsh/ui/icon.tsx`：封装 `<Icon name size color />`，通过 NSH `*.svg` 导入与 `tintColor` 实现矢量渲染与自动主题着色。
3. **构建 `mobile-nsh/ui/` 共享组件库**
   - `mobile-nsh/ui/button.tsx`：`<AppButton>`（`variant`: `primary` / `secondary` / `tonal` / `outline` / `ghost` / `destructive`；`size`: `sm` / `md` / `lg`；前置图标与 `loading` 状态；圆角、44pt 最小触控高度、`active:opacity-75`、`disabled:opacity-40`）与 `<IconButton>`。
   - `mobile-nsh/ui/surface.tsx`：`<Card>`、`<SectionHeader>`（区段标题 + 可选操作链接）、`<GroupedList>` + `<ListRow>`（左图标 + 标题/副标题 + 右侧值/徽章/箭头 + 发丝分隔线）、`<Divider>`。
   - `mobile-nsh/ui/chip.tsx`：`<Chip>`（选中态胶囊、筛选词条、可删除标签）、`<Badge>`（`neutral` / `primary` / `success` / `warning` / `danger` 角标与状态徽章）。
   - `mobile-nsh/ui/input.tsx`：`<SearchBar>`（圆角搜索框 + 搜索图标 + 清除按钮）、`<TextField>`（字段标签 + 规范边框输入框 + 错误提示）。
   - `mobile-nsh/ui/sheet.tsx`：`<BottomSheet>`（基于 `nsh/base` `Sheet`，含拖拽指示条、标题栏、圆角顶边、安全区底部留白、半透明遮罩）与 `<PickerTrigger>`（统一下拉触发按钮）。
   - `mobile-nsh/ui/controls.tsx`：`<SegmentedControl>`（基于 `nsh/base` `Tabs`）、`<SettingSwitchRow>`（基于 `nsh/base` `Switch`）、`<ProgressBar>`（基于 `nsh/base` `Progress`）、`<EmptyState>`、`<ErrorBanner>`、`<NoticeBar>`、`<Skeleton>`。

**Phase 0 自动退出门禁**：
- `nsh check` 零错误通过；
- 新增 `mobile-nsh/tests/ui-design-lint.test.mjs` 通过（校验 SVG 图标映射完整性及浅/深色令牌 WCAG AA 对比度）；
- 独立 UI 预览夹具在 Android 模拟器上验证按钮、卡片、输入框、Switch、Progress 的表面色差与对比度达标。

---

### Phase 1：重构应用信息架构与顶层导航

**目标**：彻底清理首页大杂烩，建立标准的多 Tab 顶层导航外壳与清晰的首页内容分区。

1. **多 Tab 顶层外壳（[App.tsx](../mobile-nsh/App.tsx)、[navigation.tsx](../mobile-nsh/navigation.tsx)）**
   - 顶层采用「常驻底部导航栏 + 激活 Tab 内容区」，支持 F16 自定义底栏（最多 4 个自定义入口 + 固定「更多」Tab）。切换顶层 Tab 直接切换激活视图并保持页面状态，二级及更深子页（详情、评论、阅读器、设置子页）推入统一 `NavStack`。
   - 平板宽屏（`horizontalSizeClass() === "regular"`）自动切换为左侧紧凑导航侧栏 + 右侧内容/分栏区；未选中详情时展示规范的 `<EmptyState>`。
   - 规范化 `NavigationBar` 样式：`bg-card` 表面、顶部 `border-t border-border`、水平安全留白 `px-2`、底部叠加 `safeArea().bottom`；每个 Tab 槽位包含「24pt 矢量图标（选中态外包 `bg-primary/15` 胶囊）+ 单行截断标签」，保留 `accessibilityLabel` 兼容既有 `导航 · *` 测试契约。
2. **重建首页与入口归类（[App.tsx](../mobile-nsh/App.tsx)、[home-cards.tsx](../mobile-nsh/home-cards.tsx)）**
   - **移出首页的低频入口**：
     - 缓存、API 设置、代理/域名前置、屏蔽作者、配置迁移、下载设置、帮助、关于 → 归入**设置中心**（分组卡片列表）；
     - 本地作品流、已下载插画、已下载书籍、打开本地漫画/小说/动图 → 归入**下载与本地库中心**；
     - 打开链接、以图搜图、稍后再看、浏览历史、推荐画师、特辑、追更系列、账号管理 → 归入**「更多」Tab 页**（顶部账号卡 + 2 列快捷宫格 + 分组入口列表）。
   - **重构首页内容**：
     - 顶栏右侧提供「账号头像/登录」「编辑首页」图标按钮；
     - **已登录态**：展示定制卡片流；每张卡片采用 `<Card>` + `<SectionHeader>`（卡片名 + 筛选副标 +「查看全部 >」）+ **横向可滚动图文封面卡片条**（取代当前纵向 48×48 文字列表），加载期显示 `<Skeleton>` 占位；
     - **访客态**：展示三块结构化内容——① 欢迎与登录引导卡（主按钮「浏览器登录」+ 次按钮「Refresh Token 登录」）；②「离线与本地」2×2 快捷卡片；③「工具」分组列表（打开链接、以图搜图、设置）。

**Phase 1 自动退出门禁**：
- 更新并跑通 `navigation.rs`、`home_cards.rs`、`startup.rs` 等 Headless 测试；
- 模拟器验证底栏左右安全留白（无贴边裁切）、顶层 Tab 切换后底栏常驻、首页首屏无低频调试按钮堆砌。

---

### Phase 2：Rust 数据接口补全

**目标**：在不破坏现有接口兼容性与多账号隔离的前提下，将 `pixeval_mako` 已获取的封面、头像、统计与简介字段透出给 TSX 界面层。

1. **扩展 `LinkDetail`（[routes.rs](../mobile-nsh/native/src/routes.rs)）**
   - 作品（插画/漫画/小说）：补充 `cover`（预览图 URL）、`aspect_ratio`、`author_id`、`author_name`、`author_avatar`、`page_count`、`is_ugoira`、`is_ai`、`total_bookmarks`、`total_view`、`create_date`、`caption`（清洗 HTML 后的纯文本简介）、`bookmarked`、`tag_translations`。
   - 用户与系列：补充 `avatar`、`background`、`cover`、`handle`、`region`、`stats`、`followed`、`caption`、`total_count`。
2. **扩展 `DiscoveryCard`（[discovery.rs](../mobile-nsh/native/src/discovery.rs)）**
   - 补充 `page_count`（多页角标）、`author_avatar`、`bookmarked`、`is_r18`、`is_ai`。
3. **扩展 `Comment`（[comments.rs](../mobile-nsh/native/src/comments.rs)）与 `OwnProfile` / `SavedAccount`（[profile.rs](../mobile-nsh/native/src/accounts/profile.rs)）**
   - 补充 `avatar` URL 字段，用于评论列表、账号切换卡、个人主页与顶栏渲染真实圆形头像。

**Phase 2 自动退出门禁**：
- `cargo test --locked --manifest-path mobile-nsh/native/Cargo.toml` 全量通过；
- 新增固定响应单测，验证新增字段序列化、缺省字段降级及超过 JS 安全整数范围的 ID 精度。

---

### Phase 3：核心浏览链路重塑（发现、作品流、搜索、详情页）

**目标**：让用户浏览作品、搜索内容与查看详情达到完整移动应用的信息密度与视觉质感。

1. **发现与作品流（[discovery.tsx](../mobile-nsh/discovery.tsx)、[work-grid.tsx](../mobile-nsh/work-grid.tsx)、[virtual-pages.tsx](../mobile-nsh/virtual-pages.tsx)、[work-filter.tsx](../mobile-nsh/work-filter.tsx)）**
   - **精简顶部控制区**：顶栏右侧放置「多选」「刷新」「本地筛选」图标；列表上方仅保留 1 排类型分段条（`<SegmentedControl>`）+ 1 排可横向滚动的紧凑筛选 Chip（来源/榜单模式/日期/公开私密/收藏标签/网格瀑布流与密度排序）。
   - **重塑作品卡片**：`rounded-xl overflow-hidden bg-card` 圆角容器 + `bg-muted` 占位底色 + 右上角半透明胶囊角标（多页数 `4P`、`GIF`、`AI`）+ 底部收藏状态/收藏数；紧凑密度支持高密度纯图画廊；多选态改用右上角勾选圆标 + 主题色描边 + 底部悬浮批量操作条。
   - **自动分页与下拉刷新**：在 `VirtualPages` 中实现滚动触底 `onEndReached` 自动加载下一页（底部紧凑加载状态与失败重试条）及下拉刷新，移除底部常驻的 `[多选][刷新][下一页]` 大按钮栏。
   - **本地筛选抽屉化**：`WorkFilter` 改为 `<BottomSheet>` 呈现表达式输入、语法诊断、自动补全 Chip 与屏蔽标签列表。
2. **搜索体验（[search.tsx](../mobile-nsh/search.tsx)、[search-filters.tsx](../mobile-nsh/search-filters.tsx)）**
   - 顶部圆角 `<SearchBar>` + `<SegmentedControl>`（插画与漫画 / 小说 / 用户）；纯数字输入展示醒目的「ID 直达卡片」。
   - 高级筛选收进 `<BottomSheet>`（使用 `Chip` 网格、`Switch`、双列数字范围输入分区呈现），主界面只保留带已选条件计数的「筛选」胶囊按钮。
   - 置顶与搜索历史改用**流式 Wrap Chip**，热门标签改用 **2 列图文封面卡片网格**（底部渐变叠字显示标签名与译名）。
3. **详情与关系管理（[pixiv-links.tsx](../mobile-nsh/pixiv-links.tsx)、[relations.tsx](../mobile-nsh/relations.tsx)、[collections.tsx](../mobile-nsh/collections.tsx)、[download-pages.tsx](../mobile-nsh/download-pages.tsx)）**
   - **作品详情**：首屏高清封面预览区（点击进入阅读器，右下角浮现页数/播放胶囊）→ 标题与元数据统计行（发布时间/尺寸或字数/浏览/收藏）→ 作者信息行（`Avatar` + 作者名 + 关注按钮）→ 横排快捷操作栏（收藏、下载/选页、评论、稍后再看、分享）→ 可折叠简介卡片 → 流式 `#Tag` 胶囊（含译名）→ 所属系列卡片与相关作品入口；复制 ID/链接、屏蔽作者/标签收进顶栏「更多」菜单或操作表。
   - **收藏与关注编辑（`RelationEditor`）**：点击收藏/关注按钮弹出 `<BottomSheet>`（公开/私密切换 + 收藏标签 Chip 编辑 + 取消收藏按钮），不再直接内联堆叠在详情页正文。
   - **用户主页 & 系列详情**：顶部头像/背景卡 + 统计数字三栏卡 + 可展开简介 + 分组入口列表。

**Phase 3 自动退出门禁**：
- 跑通 `discovery.rs`、`search.rs`、`links.rs`、`work_activity.rs` 及模拟器 `work_grid.py`、`pixeval_links.py`、`tablet_details.py`；
- 模拟器像素断言确认详情页封面、热门标签卡与网格缩略图真实绘制非空白内容。

---

### Phase 4：沉浸式阅读器与评论体验重塑

**目标**：消除阅读器工具栏跳动与简陋按钮排版，统一评论区社交列表样式。

1. **图片与漫画阅读器（[reader.tsx](../mobile-nsh/reader.tsx)、[artwork-gallery.tsx](../mobile-nsh/artwork-gallery.tsx)、[page-picker.tsx](../mobile-nsh/page-picker.tsx)、[reader-playback.tsx](../mobile-nsh/reader-playback.tsx)）**
   - 全屏纯黑画布（`bg-black`），顶栏与底栏改为**绝对定位半透明悬浮层**，单击显隐工具栏时画布零位移。
   - 底部悬浮控制条精简为单行图标操作（页码画廊、阅读模式切换、分享/保存、更多设置）；将旋转、镜像、原图切换、自动播放参数与相邻作品切换收进 `<BottomSheet>`；`PagePicker` 升级为带 `Slider` 与横向缩略图画廊的底部面板。
2. **Ugoira 动图播放器（[App.tsx](../mobile-nsh/App.tsx)）**
   - 纯黑画布 + 底部半透明播放控制条（播放/暂停图标按钮 + 帧进度 `Slider` + 帧号/总时长 + 重播按钮）。
3. **小说阅读器（[App.tsx](../mobile-nsh/App.tsx)、[novel-contents.tsx](../mobile-nsh/novel-contents.tsx)、[novel-appearance.tsx](../mobile-nsh/novel-appearance.tsx)）**
   - 保持窄屏 2.0× 系统字号下工具栏安全换行与零裁切；排版设置改用 `<BottomSheet>`，包含 5 张可视化主题色卡预览（跟随系统/浅色/护眼/深色/纯黑）+ `Slider` 调节字号/行高/边距 + 字重与字体选择器。
4. **评论与回复（[comments.tsx](../mobile-nsh/comments.tsx)、[comment-composer.tsx](../mobile-nsh/comment-composer.tsx)）**
   - 社交列表排版：左侧圆形 `Avatar`，右侧「昵称 + 日期 + 正文/内联 Emoji/贴纸 + 紧凑底部操作行（回复/查看回复、删除）」，项间以发丝线分隔。
   - 回复框支持实时字数统计（`N / 140`），Emoji 与贴纸选择器改为规整多列网格。

**Phase 4 自动退出门禁**：
- 跑通 `reader.rs`、`novel.rs`、`ugoira.rs` 及模拟器 `page_gestures.py`、`chapter_turns.py`、`ugoira_large.py`、`text_scale.py --reader-controls`、`talkback.py --reader`；
- 模拟器新增悬浮工具栏显隐前后画布中心像素零位移断言。

---

### Phase 5：下载中心、订阅、工具与设置体系收官

**目标**：统一全部剩余功能页的卡片质感、表单控件与状态呈现。

1. **下载与本地库中心（[download-queue.tsx](../mobile-nsh/download-queue.tsx)、[subscriptions.tsx](../mobile-nsh/subscriptions.tsx)、[bookshelf.tsx](../mobile-nsh/bookshelf.tsx)）**
   - **普通下载**：顶部 `<SearchBar>` + 横向状态筛选 Chip + 顶栏「多选」「设置」图标；任务卡片包含标题/作者、彩色状态 `<Badge>`、真实 `<ProgressBar>` 进度条、主动作图标按钮与更多菜单，展开成品列表展示清晰文件行。
   - **订阅下载**：顶部同步概览卡片（同步状态徽章、上次同步时间、待处理数、「全部同步」主按钮与「添加」「设置」按钮）；订阅源为可折叠卡片，配置表单收入 `<BottomSheet>` 并改用 `<SettingSwitchRow>`。
   - **本地书架与本地文件入口**：卡片化列表呈现，并将本地打开漫画/小说/动图整理为清晰的快捷操作卡。
2. **以图搜图（[image-search.tsx](../mobile-nsh/image-search.tsx)）**
   - 顶部虚线边框选图/粘贴卡片（展示已选图片缩略图预览与清除按钮）+ 主按钮「开始搜图」；API Key 配置折叠收纳；结果项展示相似度彩色徽章 + 平台标签 + Booru 分类标签 Wrap Chip。
3. **首页与导航编辑器（[home-cards.tsx](../mobile-nsh/home-cards.tsx)、[navigation.tsx](../mobile-nsh/navigation.tsx)）**
   - 规范化可排序列表行（左侧拖拽图标 + 名称/参数摘要 + 操作按钮），保留 [editor-actions.tsx](../mobile-nsh/editor-actions.tsx) 对 Android 键盘 Tab/Enter 的焦点可达性；导入/导出/恢复默认收归统一操作区。
4. **设置、账号、帮助与关于页**（[accounts.tsx](../mobile-nsh/accounts.tsx)、[account-profile.tsx](../mobile-nsh/account-profile.tsx)、[cache-settings.tsx](../mobile-nsh/cache-settings.tsx)、[download-settings.tsx](../mobile-nsh/download-settings.tsx)、[request-settings.tsx](../mobile-nsh/request-settings.tsx)、[proxy-settings.tsx](../mobile-nsh/proxy-settings.tsx)、[network-routes.tsx](../mobile-nsh/network-routes.tsx)、[settings-transfer.tsx](../mobile-nsh/settings-transfer.tsx)、[blocked-users.tsx](../mobile-nsh/blocked-users.tsx)、[help.tsx](../mobile-nsh/help.tsx)、[about.tsx](../mobile-nsh/about.tsx)）
   - 全部重构为**分组卡片列表（Grouped Inset Settings）**，布尔选项统一使用 `<Switch>`，路径宏预览区使用等宽代码风格卡片，账号页顶部展示头像/UID/AI 显示开关卡片，帮助与关于页使用 `<SegmentedControl>` 切换子区段。

**Phase 5 自动退出门禁**：
- 跑通 `queue.rs`、`queue_batch.rs`、`subscriptions.rs`、`output_settings.rs`、`image_search.rs`、`accounts.rs`、`settings_transfer.rs`、`about.rs`、`help.rs` 及对应模拟器脚本。

---

### Phase 6：全自动视觉、几何与体验回归门禁

**目标**：建立无需真机、无需人工看图的三层自动化验收防线，确保改版质量可量化、可重复回归。

| 层级 | 执行方式 | 覆盖范围与判定标准 |
|---|---|---|
| Layer 1 · 主机静态门禁 | `nsh check` & `node --test mobile-nsh/tests/*.test.mjs` | TypeScript 类型与 Bundle 编译；四语资源零缺漏（[translation-catalogs.test.mjs](../mobile-nsh/tests/translation-catalogs.test.mjs)）；`ui-design-lint.test.mjs` 静态扫描禁止业务页使用裸 `<Button>`/`<Input>`、校验全部图标映射真实 SVG、校验浅/深色令牌 WCAG AA 对比度（正文 ≥ 4.5:1，控件 ≥ 3.0:1）。 |
| Layer 2 · Rust & Headless UI | `cargo test --locked --manifest-path mobile-nsh/native/Cargo.toml` | 全量状态机、多账号隔离、Tab/Stack 导航、BottomSheet 取消/提交、扩展字段序列化、离线夹具渲染与无障碍名称。 |
| Layer 3 · Android 模拟器视觉/几何审计 | `python mobile-nsh/tests/ui_quality_audit.py SERIAL`（API 26 & 37 x86_64） | 覆盖 `390×844` / `360×800` / `1024×768`、系统字号 `1.0×` / `1.5×` / `2.0×`、浅色 / 深色模式，自动执行 5 类程序化断言：<br>1. **零裁切断言**：`uiautomator dump` 所有可见节点边界位于 `[0, W] × [0, H]` 内，底栏首尾项距屏边 ≥ 4dp；<br>2. **零重叠与热区断言**：同级可点击元素无异常交叠，可点击节点满足 ≥ 44dp 最小触控尺寸；<br>3. **视觉层级与对比度断言**：`adb screencap` + `PIL` 自动采样页面底色、卡片表面、主按钮与底栏像素，验证存在明确表面色差与文字对比度；<br>4. **非空图文渲染断言**：离线固定夹具下作品流缩略图、详情封面、热门标签卡与图标区域像素方差高于阈值；<br>5. **性能与既有用例护栏**：复跑 `mixed_flow.py`、`chapter_turns.py`、`work_grid.py`、`system_theme.py`、`navigation_language.py`、`talkback.py`，确保 p95 帧耗时、PSS 内存、四语、动态取色与读屏无回退。 |

---

## 四、落地防坑约束

1. **按阶段小步提交**：严格按 Phase 0 → Phase 6 顺序推进，每个 Phase 完成并跑通对应自动门禁后再进入下一阶段。
2. **保护既有测试契约**：改造期间保留核心 `testID`（如 `online-work-grid`、`search-words`、`queue-search`、`home-preview-*`）与语义化 `accessibilityLabel`；因信息架构迁移位置的入口，在同一 Phase 内同步更新对应测试的导航路径。
3. **四语同步更新**：新增或调整 `mobile-nsh/locales/*.json` 词条时必须同步补齐 `zh` / `en` / `fr` / `ru` 四语，确保 `translation-catalogs.test.mjs` 始终通过。
