using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Presenters;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Shapes;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Tokens;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Utilities;
using Pixeval.Views.ViewContainers;
using TabView.Avalonia;
using TabView.Avalonia.Primitives;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class TabContainerClosingAndThemeTests
{
    private const double MinWcagContrast = 4.5;
    private static readonly Color MagentaFallback = Color.FromArgb(255, 255, 0, 255);

    private static readonly string[] ExpectedTabViewBrushKeys =
    [
        "TabControlWindowActiveBackgroundBrush",
        "TabItemBackgroundBrush",
        "SelectedTabItemBackgroundBrush",
        "TabItemHeaderForegroundSelected",
        "TabItemHeaderForegroundSelectedPointerOver",
        "TabItemHeaderForegroundUnselected",
        "TabItemHeaderForegroundUnselectedPointerOver",
        "TabItemHeaderBackgroundUnselectedPointerOver",
        "TabItemRightSeparatorBackgroundBrush",
        "CloseItemButtonForeground",
        "CloseItemButtonPointerOverBrush",
        "CloseItemButtonPressedBrush",
        "AddItemCommandButtonBackgroundPointerOverBrush",
        "AddItemCommandButtonBackgroundPressedBrush",
        "AddItemCommandButtonForegroundPointerOverBrush",
        "InactiveWindowAddCommandButtonForegroundBrush",
        "InactiveWindowAddCommandButtonPointerOverForegroundBrush"
    ];

    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task BackgroundTabClosingPreservesActivePageLifecycleAndSyncsSelectedIndex() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            await VerifyCloseBeforeAndAfterActiveAsync(CloseKind.ClosePageApi);
            await VerifyCloseBeforeAndAfterActiveAsync(CloseKind.CloseButtonCommand);
            await VerifyCloseBeforeAndAfterActiveAsync(CloseKind.MiddleClick);
            await VerifyContextMenuCloseScopesAsync();
        });

    [TestMethod]
    public Task ActiveTabClosingSelectsNeighborAndTabClosingVetoCancelsCleanly() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var host = new PageTestHost();
            var p0 = new TrackedPage("Tab 0");
            var p1 = new TrackedPage("Tab 1");
            var p2 = new TrackedPage("Tab 2");
            var window = CreateWindow(host.Shell);

            try
            {
                window.Show();
                await SetupThreeTabsWithMiddleActiveAsync(host, window, p0, p1, p2);

                var tabsView = GetTabsView(host.Shell);
                var veto = true;
                tabsView.TabClosing += (_, e) =>
                {
                    if (veto)
                        e.Cancel = true;
                };

                // Veto closing background tab (index 0) via close button and middle-click.
                var item0 = GetRealizedTabItem(tabsView, p0);
                ClickCloseButton(window, item0);
                await RenderAsync(window);
                AssertStatePreservedAfterVeto(host.Shell, tabsView, [p0, p1, p2], p1, expectedSelectedIndex: 1);

                MiddleClickTabBody(window, item0);
                await RenderAsync(window);
                AssertStatePreservedAfterVeto(host.Shell, tabsView, [p0, p1, p2], p1, expectedSelectedIndex: 1);

                // Veto closing active tab (index 1) via close button and middle-click.
                var item1 = GetRealizedTabItem(tabsView, p1);
                ClickCloseButton(window, item1);
                await RenderAsync(window);
                AssertStatePreservedAfterVeto(host.Shell, tabsView, [p0, p1, p2], p1, expectedSelectedIndex: 1);

                MiddleClickTabBody(window, item1);
                await RenderAsync(window);
                AssertStatePreservedAfterVeto(host.Shell, tabsView, [p0, p1, p2], p1, expectedSelectedIndex: 1);

                // Lift veto and close active tab p1 via close button -> selects neighbor p2 and disposes p1 once.
                veto = false;
                ClickCloseButton(window, item1);
                await RenderAsync(window);

                Assert.AreEqual(2, host.Shell.Pages.Count);
                Assert.AreEqual(1, p1.DisposeCount);
                Assert.AreEqual(0, p0.DisposeCount);
                Assert.AreEqual(0, p2.DisposeCount);
                Assert.AreSame(p2, host.Shell.SelectedPage);
                Assert.AreEqual(1, tabsView.SelectedIndex);

                // Close active tab p2 via middle-click -> selects remaining neighbor p0 and disposes p2 once.
                var item2 = GetRealizedTabItem(tabsView, p2);
                MiddleClickTabBody(window, item2);
                await RenderAsync(window);

                Assert.AreEqual(1, host.Shell.Pages.Count);
                Assert.AreEqual(1, p2.DisposeCount);
                Assert.AreEqual(0, p0.DisposeCount);
                Assert.AreSame(p0, host.Shell.SelectedPage);
                Assert.AreEqual(0, tabsView.SelectedIndex);

                // Close the last remaining tab via close button -> closes window and disposes p0 exactly once.
                var lastClosed = false;
                window.Closed += (_, _) => lastClosed = true;
                var lastItem = GetRealizedTabItem(tabsView, p0);
                ClickCloseButton(window, lastItem);
                await UntilAsync(() => lastClosed);
                await RenderAsync();

                Assert.AreEqual(0, host.Shell.Pages.Count);
                Assert.AreEqual(1, p0.DisposeCount);

                // Verify idempotency of CloseAllPages after window close.
                host.Shell.CloseAllPages();
                Assert.AreEqual(1, p0.DisposeCount);
                Assert.AreEqual(1, p1.DisposeCount);
                Assert.AreEqual(1, p2.DisposeCount);
            }
            finally
            {
                window.Close();
                await RenderAsync();
            }

            // Also verify CloseAllPages + subsequent Window.Close disposes every page exactly once.
            var host2 = new PageTestHost();
            var a = new TrackedPage("A");
            var b = new TrackedPage("B");
            var window2 = CreateWindow(host2.Shell);
            try
            {
                window2.Show();
                host2.Content = a;
                await RenderAsync(window2);
                host2.Shell.NavigateTo(b);
                await RenderAsync(window2);

                host2.Shell.CloseAllPages();
                host2.Shell.CloseAllPages();
                await RenderAsync(window2);
                Assert.AreEqual(0, host2.Shell.Pages.Count);
                Assert.AreEqual(1, a.DisposeCount);
                Assert.AreEqual(1, b.DisposeCount);
            }
            finally
            {
                window2.Close();
                await RenderAsync();
            }

            Assert.AreEqual(1, a.DisposeCount);
            Assert.AreEqual(1, b.DisposeCount);
        });

    [TestMethod]
    public Task AddTabButtonAndInterTabTearOffHostWorkAcrossNavigationConfigs() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            using var fixture = new OfflineSearchFixture(App.AppViewModel.MakoClient);
            var originalYaml = App.AppViewModel.NavigationMenuYamlText;
            var iconUri = new Uri("avares://Pixeval/Assets/logo.ico");
            var host = new PageTestHost();
            var sourceWindow = new Window
            {
                RequestedThemeVariant = ThemeVariant.Light,
                Content = host.Shell
            }.Init(
                "Pixeval TearOff Source",
                iconUri,
                width: 920,
                height: 640,
                minWidth: 360,
                minHeight: 320);

            Window? tornWindow = null;
            try
            {
                fixture.AiShowResponseFactory ??= (_, _) => Task.FromResult("""{"ai_show_settings":{"is_ai_show":false}}""");
                await App.AppViewModel.MakoClient.SetTokenAsync("fixture-tab-add");
                await App.AppViewModel.MakoClient.ValidateTokenAsync();

                var initial = new TrackedPage("Initial");
                host.Content = initial;
                host.Shell.SetInterTabController(true);
                sourceWindow.Show();
                await RenderAsync(sourceWindow);

                var tabsView = GetTabsView(host.Shell);
                Assert.IsTrue(host.Shell.CanCreateNewTab);
                Assert.IsTrue(tabsView.ShowDefaultAddButton);

                var addButton = FindAddButton(tabsView);
                Assert.IsTrue(addButton.IsVisible);

                var expectedNewTabType = NavigationYamlParser.ParseOrDefault(App.AppViewModel.NavigationMenuYamlText).NewTabPage!.PageType!;
                Click(sourceWindow, addButton);
                await UntilAsync(() => host.Shell.Pages.Count == 2);
                await RenderAsync(sourceWindow);

                Assert.IsInstanceOfType(host.Shell.SelectedPage, expectedNewTabType);
                Assert.AreEqual(1, host.Navigations);
                Assert.AreEqual(expectedNewTabType, host.LastPageType);

                // Verify Tear-off InterTabClient produces an independent Window + TabViewContainer with Fork metadata.
                var controller = tabsView.InterTabController;
                Assert.IsNotNull(controller);
                Assert.IsNotNull(controller.InterTabClient);

                var tornHost = controller.InterTabClient.GetNewHost(controller, new TabsHost(sourceWindow, tabsView));
                tornWindow = tornHost.Window;
                Assert.IsNotNull(tornWindow);
                Assert.IsFalse(ReferenceEquals(sourceWindow, tornWindow));
                var tornContainer = Assert.IsInstanceOfType<TabViewContainer>(tornWindow.Content);
                Assert.IsFalse(ReferenceEquals(host.Shell, tornContainer));
                Assert.AreSame(GetTabsView(tornContainer), tornHost.TabsControl);
                Assert.IsNotNull(tornHost.TabsControl.InterTabController);
                Assert.AreEqual(sourceWindow.Title, tornWindow.Title);
                Assert.AreEqual(sourceWindow.Width, tornWindow.Width);
                Assert.AreEqual(sourceWindow.Height, tornWindow.Height);
                Assert.AreEqual(sourceWindow.MinWidth, tornWindow.MinWidth);
                Assert.AreEqual(sourceWindow.MinHeight, tornWindow.MinHeight);
                Assert.AreEqual(sourceWindow.Icon, tornWindow.Icon);
                Assert.IsTrue(tornWindow.ExtendClientAreaToDecorationsHint);
                Assert.AreEqual(WindowDecorations.Full, tornWindow.WindowDecorations);

                var tornPage = new TrackedPage("Torn");
                tornContainer.NavigateTo(tornPage);
                tornWindow.Show();
                await RenderAsync(tornWindow);
                Assert.AreSame(tornPage, tornContainer.SelectedPage);
                Assert.AreSame(tornContainer, TopLevel.GetTopLevel(tornPage)?.ViewContainer);

                tornWindow.Close();
                await RenderAsync();
                tornWindow = null;
                Assert.AreEqual(1, tornPage.DisposeCount);
                Assert.AreEqual(2, host.Shell.Pages.Count);
                Assert.AreEqual(0, initial.DisposeCount);

                // Verify newTab: null disables CanCreateNewTab, hides +, and AddItemCommand becomes a no-op.
                App.AppViewModel.NavigationMenuYamlText = """
                    newTab: null
                    header:
                      - page: Settings
                    footer:
                      - page: Extensions
                    """;
                host.Shell.ReloadNavigation();
                await RenderAsync(sourceWindow);

                Assert.IsFalse(host.Shell.CanCreateNewTab);
                Assert.IsFalse(tabsView.ShowDefaultAddButton);
                Assert.IsFalse(addButton.IsVisible);
                var countBefore = host.Shell.Pages.Count;
                tabsView.AddItemCommand.Execute(null);
                await RenderAsync(sourceWindow);
                Assert.AreEqual(countBefore, host.Shell.Pages.Count);
            }
            finally
            {
                tornWindow?.Close();
                sourceWindow.Close();
                await RenderAsync();
                App.AppViewModel.NavigationMenuYamlText = originalYaml;
                await App.AppViewModel.MakoClient.ClearTokenAsync();
            }
        });

    [TestMethod]
    public Task TabStripMaterialTokensAndWcagContrastResolveAcrossThemes() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            using var fixture = new OfflineSearchFixture(App.AppViewModel.MakoClient);
            fixture.AiShowResponseFactory ??= (_, _) => Task.FromResult("""{"ai_show_settings":{"is_ai_show":false}}""");
            await App.AppViewModel.MakoClient.SetTokenAsync("fixture-tab-theme");
            await App.AppViewModel.MakoClient.ValidateTokenAsync();

            try
            {
                var host = new PageTestHost();
                var p0 = new TrackedPage("Background Left") { Header = "Background Left" };
                var p1 = new TrackedPage("Active Tab") { Header = "Active Tab" };
                var p2 = new TrackedPage("Background Right") { Header = "Background Right" };
                var window = new Window
                {
                    Width = 1000,
                    Height = 720,
                    RequestedThemeVariant = ThemeVariant.Light,
                    Content = host.Shell
                };

                try
                {
                    window.Show();
                    await SetupThreeTabsWithMiddleActiveAsync(host, window, p0, p1, p2);
                    var tabsView = GetTabsView(host.Shell);
                    AssertDragTabControlTemplateParts(tabsView, p1);

                    foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                    {
                        window.RequestedThemeVariant = theme;
                        await RenderAsync(window);

                        var surface = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.Surface);
                        var surfaceContainer = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.SurfaceContainer);
                        var surfaceContainerHigh = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.SurfaceContainerHigh);
                        var surfaceContainerHighest = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.SurfaceContainerHighest);
                        var onSurface = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.OnSurface);
                        var onSurfaceVariant = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.OnSurfaceVariant);
                        var outlineVariant = ResolveTokenColor(tabsView, theme, MaterialTokens.Sys.Color.OutlineVariant);

                        var expectedResourceColors = new Dictionary<string, Color>
                        {
                            ["TabControlWindowActiveBackgroundBrush"] = surface,
                            ["TabItemBackgroundBrush"] = surface,
                            ["SelectedTabItemBackgroundBrush"] = surfaceContainerHigh,
                            ["TabItemHeaderForegroundSelected"] = onSurface,
                            ["TabItemHeaderForegroundSelectedPointerOver"] = onSurface,
                            ["TabItemHeaderForegroundUnselected"] = onSurfaceVariant,
                            ["TabItemHeaderForegroundUnselectedPointerOver"] = onSurface,
                            ["TabItemHeaderBackgroundUnselectedPointerOver"] = surfaceContainer,
                            ["TabItemRightSeparatorBackgroundBrush"] = outlineVariant,
                            ["CloseItemButtonForeground"] = onSurfaceVariant,
                            ["CloseItemButtonPointerOverBrush"] = onSurface,
                            ["CloseItemButtonPressedBrush"] = surfaceContainerHighest,
                            ["AddItemCommandButtonBackgroundPointerOverBrush"] = surfaceContainerHigh,
                            ["AddItemCommandButtonBackgroundPressedBrush"] = surfaceContainerHighest,
                            ["AddItemCommandButtonForegroundPointerOverBrush"] = onSurface,
                            ["InactiveWindowAddCommandButtonForegroundBrush"] = onSurfaceVariant,
                            ["InactiveWindowAddCommandButtonPointerOverForegroundBrush"] = onSurface
                        };

                        CollectionAssert.AreEquivalent(ExpectedTabViewBrushKeys, expectedResourceColors.Keys.ToArray());
                        foreach (var (key, expectedColor) in expectedResourceColors)
                            AssertThemeResourceColor(tabsView, theme, key, expectedColor);

                        var selectedTab = GetRealizedTabItem(tabsView, p1);
                        var unselectedTab = GetRealizedTabItem(tabsView, p0);

                        // Selected tab rest state
                        AssertBrushEquals(surfaceContainerHigh, selectedTab.Background, $"Selected tab Background ({theme.Key})");
                        var selectedHeaderText = FindTabHeaderTextBlock(selectedTab);
                        AssertBrushEquals(onSurface, selectedHeaderText.Foreground, $"Selected tab header Foreground ({theme.Key})");
                        AssertContrastAtLeast(selectedHeaderText.Foreground, selectedTab.Background, $"Selected tab rest ({theme.Key})");

                        // Unselected tab rest state
                        AssertBrushEquals(surface, unselectedTab.Background, $"Unselected tab Background ({theme.Key})");
                        var unselectedHeaderText = FindTabHeaderTextBlock(unselectedTab);
                        AssertBrushEquals(onSurfaceVariant, unselectedHeaderText.Foreground, $"Unselected tab header Foreground ({theme.Key})");
                        AssertContrastAtLeast(unselectedHeaderText.Foreground, unselectedTab.Background, $"Unselected tab rest ({theme.Key})");

                        // Unselected tab separator
                        var separator = unselectedTab.GetVisualDescendants().OfType<Border>().Single(static b => b.Name is "PART_RightBorder");
                        AssertBrushEquals(outlineVariant, separator.Background, $"Unselected tab separator ({theme.Key})");

                        // Unselected tab pointerover state
                        var unselectedBodyPoint = new Point(
                            TranslateBounds(unselectedTab, window).Left + 16,
                            TranslateBounds(unselectedTab, window).Center.Y);
                        window.MouseMove(unselectedBodyPoint);
                        await RenderAsync(window);
                        AssertBrushEquals(surfaceContainer, unselectedTab.Background, $"Unselected tab hover Background ({theme.Key})");
                        AssertBrushEquals(onSurface, unselectedHeaderText.Foreground, $"Unselected tab hover Foreground ({theme.Key})");
                        AssertContrastAtLeast(unselectedHeaderText.Foreground, unselectedTab.Background, $"Unselected tab hover ({theme.Key})");

                        // Close button states on selected and unselected tabs
                        await AssertCloseButtonContrastAsync(window, selectedTab, surfaceContainerHigh, onSurfaceVariant, onSurface, surfaceContainerHighest, theme.Key.ToString()!);
                        await AssertCloseButtonContrastAsync(window, unselectedTab, surfaceContainer, onSurfaceVariant, onSurface, surfaceContainerHighest, theme.Key.ToString()!);

                        // Add button (+) rest, hover, and pressed states
                        var addButton = FindAddButton(tabsView);
                        Assert.IsTrue(addButton.IsVisible);
                        window.MouseMove(new Point(2, 2));
                        await RenderAsync(window);

                        var addGlyph = addButton.GetVisualDescendants().OfType<Path>().Single();
                        var surfaceBrush = new SolidColorBrush(surface);
                        AssertBrushEquals(onSurfaceVariant, addGlyph.Fill, $"Add button rest Fill ({theme.Key})");
                        AssertContrastAtLeast(addGlyph.Fill, surfaceBrush, $"Add button rest ({theme.Key})");

                        var addCenter = TranslateBounds(addButton, window).Center;
                        window.MouseMove(addCenter);
                        await RenderAsync(window);
                        AssertBrushEquals(surfaceContainerHigh, addButton.Background, $"Add button hover Background ({theme.Key})");
                        AssertBrushEquals(onSurface, addGlyph.Fill, $"Add button hover Fill ({theme.Key})");
                        AssertContrastAtLeast(addGlyph.Fill, addButton.Background, $"Add button hover ({theme.Key})");

                        window.MouseDown(addCenter, MouseButton.Left);
                        await RenderAsync(window);
                        AssertBrushEquals(surfaceContainerHighest, addButton.Background, $"Add button pressed Background ({theme.Key})");
                        AssertBrushEquals(onSurface, addGlyph.Fill, $"Add button pressed Fill ({theme.Key})");
                        AssertContrastAtLeast(addGlyph.Fill, addButton.Background, $"Add button pressed ({theme.Key})");

                        // Move pointer away before MouseUp so the click does not open a new tab mid-loop.
                        var outsidePoint = new Point(2, window.Height - 2);
                        window.MouseMove(outsidePoint);
                        window.MouseUp(outsidePoint, MouseButton.Left);
                        await RenderAsync(window);

                        // Inactive add button contrast check
                        var inactiveRestBrush = new SolidColorBrush(onSurfaceVariant);
                        var inactiveHoverBrush = new SolidColorBrush(onSurface);
                        AssertContrastAtLeast(inactiveRestBrush, surfaceBrush, $"Add button inactive rest ({theme.Key})");
                        AssertContrastAtLeast(inactiveHoverBrush, new SolidColorBrush(surfaceContainerHigh), $"Add button inactive hover ({theme.Key})");
                    }
                }
                finally
                {
                    window.Close();
                    await RenderAsync();
                }
            }
            finally
            {
                await App.AppViewModel.MakoClient.ClearTokenAsync();
            }
        });

    private async Task VerifyCloseBeforeAndAfterActiveAsync(CloseKind kind)
    {
        var host = new PageTestHost();
        var p0 = new TrackedPage("Tab 0");
        var p1 = new TrackedPage("Tab 1");
        var p2 = new TrackedPage("Tab 2");
        var window = CreateWindow(host.Shell);

        try
        {
            window.Show();
            await SetupThreeTabsWithMiddleActiveAsync(host, window, p0, p1, p2);
            var tabsView = GetTabsView(host.Shell);
            AssertDragTabControlTemplateParts(tabsView, p1);

            // 1. Close background tab BEFORE active (index 0).
            await CloseTabViaKindAsync(host.Shell, tabsView, window, p0, kind);
            Assert.AreEqual(2, host.Shell.Pages.Count);
            Assert.AreSame(p1, host.Shell.SelectedPage);
            Assert.AreSame(p1, tabsView.SelectedPage);
            Assert.AreEqual(0, tabsView.SelectedIndex, $"SelectedIndex must sync after closing index 0 via {kind}.");
            Assert.AreEqual(1, p1.LoadedCount, $"Active page LoadedCount must stay 1 via {kind}.");
            Assert.AreEqual(0, p1.UnloadedCount, $"Active page UnloadedCount must stay 0 via {kind}.");
            Assert.AreEqual(0, p1.DisposeCount);
            Assert.IsTrue(p1.IsLoaded);
            Assert.IsTrue(GetRealizedTabItem(tabsView, p1).IsSelected);
            Assert.AreEqual(1, p0.DisposeCount);

            // 2. Close background tab AFTER active (now at index 1).
            await CloseTabViaKindAsync(host.Shell, tabsView, window, p2, kind);
            Assert.AreEqual(1, host.Shell.Pages.Count);
            Assert.AreSame(p1, host.Shell.SelectedPage);
            Assert.AreSame(p1, tabsView.SelectedPage);
            Assert.AreEqual(0, tabsView.SelectedIndex, $"SelectedIndex must stay 0 after closing trailing tab via {kind}.");
            Assert.AreEqual(1, p1.LoadedCount);
            Assert.AreEqual(0, p1.UnloadedCount);
            Assert.AreEqual(0, p1.DisposeCount);
            Assert.IsTrue(p1.IsLoaded);
            Assert.IsTrue(GetRealizedTabItem(tabsView, p1).IsSelected);
            Assert.AreEqual(1, p2.DisposeCount);
        }
        finally
        {
            window.Close();
            await RenderAsync();
        }

        Assert.AreEqual(1, p0.DisposeCount);
        Assert.AreEqual(1, p1.DisposeCount);
        Assert.AreEqual(1, p2.DisposeCount);
    }

    private async Task VerifyContextMenuCloseScopesAsync()
    {
        // Case A: CloseTabsToLeft & CloseTabsToRight + disabled states on empty sides.
        var host = new PageTestHost();
        var p0 = new TrackedPage("Tab 0");
        var p1 = new TrackedPage("Tab 1");
        var p2 = new TrackedPage("Tab 2");
        var window = CreateWindow(host.Shell);

        try
        {
            window.Show();
            await SetupThreeTabsWithMiddleActiveAsync(host, window, p0, p1, p2);
            var tabsView = GetTabsView(host.Shell);

            // Check edge tab disabled state for CloseTabsToLeft on index 0.
            var item0 = GetRealizedTabItem(tabsView, p0);
            var leftMenuOnFirst = await OpenTabContextMenuAsync(window, item0);
            AssertMenuItemsEnabled(leftMenuOnFirst, others: true, left: false, right: true);
            leftMenuOnFirst.Close();
            await RenderAsync(window);

            // Check edge tab disabled state for CloseTabsToRight on index 2.
            var item2 = GetRealizedTabItem(tabsView, p2);
            var rightMenuOnLast = await OpenTabContextMenuAsync(window, item2);
            AssertMenuItemsEnabled(rightMenuOnLast, others: true, left: true, right: false);
            rightMenuOnLast.Close();
            await RenderAsync(window);

            // Invoke CloseTabsToLeft on active middle tab p1.
            var item1 = GetRealizedTabItem(tabsView, p1);
            var middleMenu = await OpenTabContextMenuAsync(window, item1);
            AssertMenuItemsEnabled(middleMenu, others: true, left: true, right: true);
            await InvokeTabContextMenuItemAsync(window, middleMenu, MainPageResources.TabContextMenu.CloseTabsToLeft);

            Assert.AreEqual(2, host.Shell.Pages.Count);
            Assert.AreSame(p1, host.Shell.SelectedPage);
            Assert.AreEqual(0, tabsView.SelectedIndex);
            Assert.AreEqual(1, p1.LoadedCount);
            Assert.AreEqual(0, p1.UnloadedCount);
            Assert.AreEqual(0, p1.DisposeCount);
            Assert.AreEqual(1, p0.DisposeCount);
            Assert.AreEqual(0, p2.DisposeCount);

            // Invoke CloseTabsToRight on active tab p1 (now at index 0).
            item1 = GetRealizedTabItem(tabsView, p1);
            middleMenu = await OpenTabContextMenuAsync(window, item1);
            AssertMenuItemsEnabled(middleMenu, others: true, left: false, right: true);
            await InvokeTabContextMenuItemAsync(window, middleMenu, MainPageResources.TabContextMenu.CloseTabsToRight);

            Assert.AreEqual(1, host.Shell.Pages.Count);
            Assert.AreSame(p1, host.Shell.SelectedPage);
            Assert.AreEqual(0, tabsView.SelectedIndex);
            Assert.AreEqual(1, p1.LoadedCount);
            Assert.AreEqual(0, p1.UnloadedCount);
            Assert.AreEqual(0, p1.DisposeCount);
            Assert.AreEqual(1, p2.DisposeCount);

            // Single remaining tab has all three close actions disabled.
            item1 = GetRealizedTabItem(tabsView, p1);
            var singleMenu = await OpenTabContextMenuAsync(window, item1);
            AssertMenuItemsEnabled(singleMenu, others: false, left: false, right: false);
            singleMenu.Close();
            await RenderAsync(window);
        }
        finally
        {
            window.Close();
            await RenderAsync();
        }

        Assert.AreEqual(1, p1.DisposeCount);

        // Case B: CloseOtherTabs on active middle tab p1 closes both p0 and p2 while keeping p1 loaded once.
        var host2 = new PageTestHost();
        var q0 = new TrackedPage("Q0");
        var q1 = new TrackedPage("Q1");
        var q2 = new TrackedPage("Q2");
        var window2 = CreateWindow(host2.Shell);
        try
        {
            window2.Show();
            await SetupThreeTabsWithMiddleActiveAsync(host2, window2, q0, q1, q2);
            var tabsView = GetTabsView(host2.Shell);

            var item1 = GetRealizedTabItem(tabsView, q1);
            var menu = await OpenTabContextMenuAsync(window2, item1);
            await InvokeTabContextMenuItemAsync(window2, menu, MainPageResources.TabContextMenu.CloseOtherTabs);

            Assert.AreEqual(1, host2.Shell.Pages.Count);
            Assert.AreSame(q1, host2.Shell.SelectedPage);
            Assert.AreEqual(0, tabsView.SelectedIndex);
            Assert.AreEqual(1, q1.LoadedCount);
            Assert.AreEqual(0, q1.UnloadedCount);
            Assert.AreEqual(0, q1.DisposeCount);
            Assert.AreEqual(1, q0.DisposeCount);
            Assert.AreEqual(1, q2.DisposeCount);
        }
        finally
        {
            window2.Close();
            await RenderAsync();
        }

        Assert.AreEqual(1, q1.DisposeCount);
    }

    private static async Task SetupThreeTabsWithMiddleActiveAsync(
        PageTestHost host,
        Window window,
        TrackedPage p0,
        TrackedPage p1,
        TrackedPage p2)
    {
        host.Content = p0;
        await RenderAsync(window);

        host.Shell.NavigateTo(p2);
        await RenderAsync(window);

        var tabsView = GetTabsView(host.Shell);
        var pages = (IList<Page>) tabsView.Pages!;
        pages.Insert(1, p1);
        host.Shell.SelectPage(p1);
        await RenderAsync(window);

        Assert.AreEqual(3, host.Shell.Pages.Count);
        Assert.AreSame(p1, host.Shell.SelectedPage);
        Assert.AreEqual(1, tabsView.SelectedIndex);
        Assert.AreEqual(1, p1.LoadedCount);
        Assert.AreEqual(0, p1.UnloadedCount);
    }

    private static async Task CloseTabViaKindAsync(
        TabViewContainer shell,
        TabsView tabsView,
        Window window,
        TrackedPage page,
        CloseKind kind)
    {
        switch (kind)
        {
            case CloseKind.ClosePageApi:
                shell.ClosePage(page);
                break;
            case CloseKind.CloseButtonCommand:
                ClickCloseButton(window, GetRealizedTabItem(tabsView, page));
                break;
            case CloseKind.MiddleClick:
                MiddleClickTabBody(window, GetRealizedTabItem(tabsView, page));
                break;
            default:
                throw new ArgumentOutOfRangeException(nameof(kind), kind, null);
        }

        await RenderAsync(window);
    }

    private static void AssertStatePreservedAfterVeto(
        TabViewContainer shell,
        TabsView tabsView,
        IReadOnlyList<TrackedPage> expectedPages,
        TrackedPage expectedSelected,
        int expectedSelectedIndex)
    {
        Assert.AreEqual(expectedPages.Count, shell.Pages.Count);
        Assert.AreSame(expectedSelected, shell.SelectedPage);
        Assert.AreSame(expectedSelected, tabsView.SelectedPage);
        Assert.AreEqual(expectedSelectedIndex, tabsView.SelectedIndex);
        Assert.AreEqual(1, expectedSelected.LoadedCount);
        Assert.AreEqual(0, expectedSelected.UnloadedCount);
        foreach (var page in expectedPages)
            Assert.AreEqual(0, page.DisposeCount);
    }

    private static void AssertDragTabControlTemplateParts(TabsView tabsView, Page selectedPage)
    {
        var dragTabControl = tabsView.GetVisualDescendants().OfType<DragTabControl>().Single();
        var scope = dragTabControl.GetVisualDescendants().OfType<Control>().ToArray();

        Assert.IsTrue(scope.Any(static c => c is TopPanel { Name: "PART_TopPanel" }));
        Assert.IsTrue(scope.Any(static c => c is Rectangle { Name: "PART_LeftDragWindowThumb" }));
        Assert.IsTrue(scope.Any(static c => c is ContentPresenter { Name: "PART_LeftHeaderContent" }));
        Assert.IsTrue(scope.Any(static c => c is ItemsPresenter { Name: "PART_ItemsPresenter" }));
        Assert.IsTrue(scope.Any(static c => c is Button { Name: "PART_AddItemButton" }));
        Assert.IsTrue(scope.Any(static c => c is Rectangle { Name: "PART_MiddleDragWindowThumb" }));
        Assert.IsTrue(scope.Any(static c => c is ContentPresenter { Name: "PART_RightHeaderContent" }));
        Assert.IsTrue(scope.Any(static c => c is Rectangle { Name: "PART_RightDragWindowThumb" }));

        var presenter = scope.OfType<ContentPresenter>().Single(static c => c.Name is "SelectedPagePresenter");
        Assert.AreSame(selectedPage, presenter.Content);
        Assert.IsFalse(scope.Any(static c => c.Name is "PART_SelectedContentHost" or "PART_SelectedContentHost2"));
    }

    private static async Task AssertCloseButtonContrastAsync(
        Window window,
        TabsViewItem tabItem,
        Color tabBackgroundColor,
        Color restForegroundColor,
        Color hoverForegroundColor,
        Color pressedBackgroundColor,
        string themeName)
    {
        var closeButton = FindCloseButton(tabItem);
        var closeGlyph = closeButton.GetVisualDescendants().OfType<Path>().Single();
        var tabBackgroundBrush = new SolidColorBrush(tabBackgroundColor);
        var center = TranslateBounds(closeButton, window).Center;

        // Rest state (pointer positioned over tab body, not close button)
        AssertBrushEquals(restForegroundColor, closeGlyph.Fill, $"Close button rest Fill ({themeName})");
        AssertContrastAtLeast(closeGlyph.Fill, tabBackgroundBrush, $"Close button rest ({themeName})");

        // Pointerover state
        window.MouseMove(center);
        await RenderAsync(window);
        AssertBrushEquals(hoverForegroundColor, closeGlyph.Fill, $"Close button hover Fill ({themeName})");
        AssertContrastAtLeast(closeGlyph.Fill, tabBackgroundBrush, $"Close button hover ({themeName})");

        // Pressed state (move away before MouseUp so the tab is not closed during theme check)
        window.MouseDown(center, MouseButton.Left);
        await RenderAsync(window);
        AssertBrushEquals(pressedBackgroundColor, closeButton.Background, $"Close button pressed Background ({themeName})");
        AssertBrushEquals(hoverForegroundColor, closeGlyph.Fill, $"Close button pressed Fill ({themeName})");
        AssertContrastAtLeast(closeGlyph.Fill, closeButton.Background, $"Close button pressed ({themeName})");

        var outsidePoint = new Point(2, window.Height - 2);
        window.MouseMove(outsidePoint);
        window.MouseUp(outsidePoint, MouseButton.Left);
        await RenderAsync(window);
    }

    private static async Task<ContextMenu> OpenTabContextMenuAsync(Window window, TabsViewItem tabItem)
    {
        var thumb = tabItem.GetVisualDescendants().OfType<LeftPressedThumb>().Single();
        var center = TranslateBounds(thumb, window).Center;
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Right);
        window.MouseUp(center, MouseButton.Right);
        await RenderAsync(window);
        if (tabItem.ContextMenu is not { IsOpen: true })
        {
            tabItem.RaiseEvent(new ContextRequestedEventArgs());
            await RenderAsync(window);
        }

        Assert.IsNotNull(tabItem.ContextMenu);
        Assert.IsTrue(tabItem.ContextMenu.IsOpen, "Tab context menu should open.");
        return tabItem.ContextMenu;
    }

    private static async Task InvokeTabContextMenuItemAsync(Window window, ContextMenu menu, string resourceKey)
    {
        var expectedHeader = I18NManager.GetResource(resourceKey);
        var menuItem = menu.Items.OfType<MenuItem>().Single(item => item.Header?.ToString() == expectedHeader);
        Assert.IsTrue(menuItem.IsEnabled, $"Expected menu item '{expectedHeader}' to be enabled.");
        menuItem.RaiseEvent(new RoutedEventArgs(MenuItem.ClickEvent));
        menu.Close();
        await RenderAsync(window);
    }

    private static void AssertMenuItemsEnabled(ContextMenu menu, bool others, bool left, bool right)
    {
        var items = menu.Items.OfType<MenuItem>().ToArray();
        Assert.AreEqual(others, items.Single(i => i.Header?.ToString() == I18NManager.GetResource(MainPageResources.TabContextMenu.CloseOtherTabs)).IsEnabled);
        Assert.AreEqual(left, items.Single(i => i.Header?.ToString() == I18NManager.GetResource(MainPageResources.TabContextMenu.CloseTabsToLeft)).IsEnabled);
        Assert.AreEqual(right, items.Single(i => i.Header?.ToString() == I18NManager.GetResource(MainPageResources.TabContextMenu.CloseTabsToRight)).IsEnabled);
    }

    private static Window CreateWindow(TabViewContainer shell) => new()
    {
        Width = 1000,
        Height = 720,
        RequestedThemeVariant = ThemeVariant.Light,
        Content = shell
    };

    private static TabsView GetTabsView(TabViewContainer shell) => shell.FindControl<TabsView>("TabsControl")!;

    private static TabsViewItem GetRealizedTabItem(TabsView tabsView, Page page) =>
        tabsView.GetVisualDescendants()
            .OfType<TabsViewItem>()
            .Single(item => ReferenceEquals(item.DataContext, page) || ReferenceEquals(item.Content, page));

    private static Button FindCloseButton(TabsViewItem tabItem) =>
        tabItem.GetVisualDescendants()
            .OfType<Button>()
            .Single(static b => b.Classes.Contains("CloseItemButtonStyle"));

    private static Button FindAddButton(TabsView tabsView) =>
        tabsView.GetVisualDescendants()
            .OfType<Button>()
            .Single(static b => b.Name is "PART_AddItemButton");

    private static TextBlock FindTabHeaderTextBlock(TabsViewItem tabItem) =>
        tabItem.GetVisualDescendants()
            .OfType<TextBlock>()
            .Single(tb => tb.Text == tabItem.Header?.ToString());

    private static void ClickCloseButton(Window window, TabsViewItem tabItem) =>
        Click(window, FindCloseButton(tabItem));

    private static void MiddleClickTabBody(Window window, TabsViewItem tabItem)
    {
        var thumb = tabItem.GetVisualDescendants().OfType<LeftPressedThumb>().Single();
        var bounds = TranslateBounds(thumb, window);
        var target = new Point(bounds.Left + Math.Min(24, bounds.Width / 3), bounds.Center.Y);
        window.MouseMove(target);
        window.MouseDown(target, MouseButton.Middle);
        window.MouseUp(target, MouseButton.Middle);
    }

    private static void Click(Window window, Control control)
    {
        var center = TranslateBounds(control, window).Center;
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Left);
        window.MouseUp(center, MouseButton.Left);
    }

    private static Rect TranslateBounds(Control control, Visual root) =>
        new(
            control.TranslatePoint(new Point(0, 0), root) ?? throw new AssertFailedException($"Could not translate {control}."),
            control.Bounds.Size);

    private static Color ResolveTokenColor(IResourceHost host, ThemeVariant theme, object tokenKey)
    {
        Assert.IsTrue(host.TryFindResource(tokenKey, theme, out var value), $"Token {tokenKey} failed to resolve in {theme.Key}.");
        return value switch
        {
            Color color => color,
            ISolidColorBrush brush => brush.Color,
            _ => throw new AssertFailedException($"Unexpected token value type {value?.GetType()} for {tokenKey}.")
        };
    }

    private static void AssertThemeResourceColor(IResourceHost host, ThemeVariant theme, string resourceKey, Color expectedColor)
    {
        Assert.IsTrue(host.TryFindResource(resourceKey, theme, out var value), $"Resource {resourceKey} failed to resolve in {theme.Key}.");
        var brush = Assert.IsInstanceOfType<ISolidColorBrush>(value, $"Resource {resourceKey} in {theme.Key} must be a SolidColorBrush.");
        Assert.AreNotEqual(MagentaFallback, brush.Color, $"{resourceKey} fell back to magenta.");
        Assert.AreEqual(expectedColor, brush.Color, $"{resourceKey} mismatch in {theme.Key}.");
    }

    private static void AssertBrushEquals(Color expectedColor, IBrush? actualBrush, string label)
    {
        var solid = actualBrush as ISolidColorBrush ?? throw new AssertFailedException($"{label} was null or not a SolidColorBrush.");
        Assert.AreNotEqual(MagentaFallback, solid.Color, $"{label} fell back to magenta.");
        Assert.AreEqual(expectedColor, solid.Color, $"{label} color mismatch.");
    }

    private static void AssertContrastAtLeast(IBrush? foreground, IBrush? background, string label)
    {
        var contrast = Contrast(foreground, background);
        Assert.IsTrue(
            contrast >= MinWcagContrast,
            $"{label} contrast {contrast:0.00} must be >= {MinWcagContrast:0.0}.");
    }

    private static double Contrast(IBrush? foreground, IBrush? background)
    {
        var bg = CompositeOver(ExtractColor(background), Colors.White);
        var fg = CompositeOver(ExtractColor(foreground), bg);
        var l1 = RelativeLuminance(fg);
        var l2 = RelativeLuminance(bg);
        return (Math.Max(l1, l2) + 0.05) / (Math.Min(l1, l2) + 0.05);
    }

    private static Color ExtractColor(IBrush? brush)
    {
        var solid = brush as ISolidColorBrush ?? throw new AssertFailedException("Expected SolidColorBrush for contrast measurement.");
        var a = (byte) Math.Clamp((int) Math.Round(solid.Color.A * solid.Opacity), 0, 255);
        return Color.FromArgb(a, solid.Color.R, solid.Color.G, solid.Color.B);
    }

    private static Color CompositeOver(Color foreground, Color background)
    {
        if (foreground.A is byte.MaxValue)
            return foreground;

        var alpha = foreground.A / 255d;
        var inverse = 1d - alpha;
        return Color.FromRgb(
            (byte) Math.Round(foreground.R * alpha + background.R * inverse),
            (byte) Math.Round(foreground.G * alpha + background.G * inverse),
            (byte) Math.Round(foreground.B * alpha + background.B * inverse));
    }

    private static double RelativeLuminance(Color color)
    {
        static double Channel(byte value)
        {
            var srgb = value / 255d;
            return srgb <= 0.03928 ? srgb / 12.92 : Math.Pow((srgb + 0.055) / 1.055, 2.4);
        }

        return 0.2126 * Channel(color.R) + 0.7152 * Channel(color.G) + 0.0722 * Channel(color.B);
    }

    private static async Task UntilAsync(Func<bool> condition)
    {
        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(10);
        while (!condition())
        {
            if (DateTime.UtcNow >= deadline)
                Assert.Fail("Timed out waiting for expected UI condition.");
            await Dispatcher.UIThread.InvokeAsync(static () => { }, DispatcherPriority.Background);
            await Task.Delay(15);
        }
    }

    private static async Task RenderAsync(Window? window = null)
    {
        await Dispatcher.UIThread.InvokeAsync(static () => { }, DispatcherPriority.Render);
        window?.CaptureRenderedFrame()?.Dispose();
        await Dispatcher.UIThread.InvokeAsync(static () => { }, DispatcherPriority.Background);
    }

    private enum CloseKind
    {
        ClosePageApi,
        CloseButtonCommand,
        MiddleClick
    }

    private sealed class TrackedPage : ContentPage, IDisposable
    {
        public TrackedPage(string title)
        {
            Header = title;
            Content = new TextBlock { Text = title };
        }

        internal int LoadedCount { get; private set; }

        internal int UnloadedCount { get; private set; }

        internal int DisposeCount { get; private set; }

        protected override void OnLoaded(RoutedEventArgs e)
        {
            base.OnLoaded(e);
            LoadedCount++;
            RaiseEvent(new ViewModelDisposalEventArgs(ViewModelDisposal.ViewModelDisposalEvent, this));
        }

        protected override void OnUnloaded(RoutedEventArgs e)
        {
            UnloadedCount++;
            base.OnUnloaded(e);
        }

        public void Dispose() => DisposeCount++;
    }
}
