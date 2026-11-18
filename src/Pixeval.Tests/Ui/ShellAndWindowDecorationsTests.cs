// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Controls.Chrome;
using Avalonia.Controls.Presenters;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Shapes;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.LogicalTree;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Common;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Services.Background;
using Pixeval.Services.Core;
using Pixeval.Storage;
using Pixeval.Utilities;
using Pixeval.ViewModels.Shell;
using Pixeval.Views.Login;
using Pixeval.Views.Settings;
using Pixeval.Views.Shell;
using TabView.Avalonia;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class ShellAndWindowDecorationsTests
{
    private const double MinWcagContrast = 4.5;
    private static readonly Color MagentaFallback = Color.FromArgb(255, 255, 0, 255);

    private static readonly Color CloseHoverExpected = Color.Parse("#FFE81123");
    private static readonly Color ClosePressedExpected = Color.Parse("#FFC50F1F");
    private static readonly Color CloseForegroundExpected = Color.Parse("#FFFFFFFF");

    private const string CustomLongNestedYaml = """
        newTab:

        header:
          - page: Login
          - folder: "超长文件夹名称 🎨🔥 Long Custom CJK Emoji Folder Header"
            icon: DesignIdeas
            children:
              - folder: "二级嵌套子文件夹 ✨ Nested Subfolder"
                icon: PeopleTeam
                children:
                  - page: Settings
                    title: "超长设置页面名称 🚀 Settings Overflow Guard"
                  - page: Extensions
          - page: Search
            title: "极长自定义搜索页面标题 🔎🖼️ Long Search Header"

        footer:
          - page: Settings
          - page: Extensions
        """;

    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task SidebarConfigurationAuthGatingCustomYamlAndAccessibilityAcrossThemesAndWidths() =>
        UiTestSession.RunAsync(TestContext, async directory =>
        {
            using var fixture = new OfflineSearchFixture(App.AppViewModel.MakoClient);
            var sessionService = App.AppViewModel.AppServiceProvider.GetRequiredService<IUserSessionService>();
            var navigationMenu = App.AppViewModel.AppServiceProvider.GetRequiredService<NavigationMenuDocument>();
            var originalYaml = navigationMenu.Text;
            try
            {
                foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    foreach (var width in new[] { 360d, 1000d })
                    {
                        navigationMenu.Text = originalYaml;
                        sessionService.OnTokenRefreshed(null);
                        Assert.IsFalse(sessionService.IsLoggedIn, "Session should start unauthenticated.");

                        var expectedDefault = NavigationYamlParser.ParseOrDefault(navigationMenu.Text);
                        var host = new PageTestHost { Content = UiTestSession.Create<LoginPage>() };
                        var shellVm = (TabViewContainerViewModel) host.Shell.DataContext!;
                        var window = new Window
                        {
                            Width = width,
                            Height = 760,
                            RequestedThemeVariant = theme,
                            Content = host.Shell
                        };

                        try
                        {
                            window.Show();
                            await RenderAsync(window);

                            AssertNavigationCollectionMatches(expectedDefault.HeaderItems, shellVm.HeaderNavigationItems);
                            AssertNavigationCollectionMatches(expectedDefault.FooterItems, shellVm.FooterNavigationItems);
                            Assert.AreEqual(expectedDefault.NewTabPage is not null, shellVm.CanCreateNewTab);

                            var tabsView = host.Shell.FindControl<TabsView>("TabsControl")!;
                            Assert.IsFalse(tabsView.ShowDefaultAddButton, "Add-tab button must stay hidden when unauthenticated.");

                            var leftDock = GetLeftRailDockPanel(tabsView);
                            AssertRailButtonsAuthState(leftDock, isLoggedIn: false);

                            var avatarButton = GetAccountAvatarButton(tabsView);
                            await AssertAccountAvatarButtonAndFlyoutAsync(avatarButton, window, isLoggedIn: false);

                            var loggingInHint = host.Shell.FindControl<TextBlock>("LoggingInDescriptionTextBlock")!;
                            AssertTokenColorMatches(
                                loggingInHint,
                                theme,
                                MaterialTokens.Sys.Color.OnSurfaceVariant,
                                loggingInHint.Foreground,
                                "LoggingInDescriptionTextBlock foreground");

                            await SignInAsync(fixture, "shell-auth-" + theme.Key);
                            await RenderAsync(window);
                            Assert.IsTrue(sessionService.IsLoggedIn, "Sign-in should update IsLoggedIn.");
                            Assert.AreEqual(expectedDefault.NewTabPage is not null, tabsView.ShowDefaultAddButton);
                            AssertRailButtonsAuthState(leftDock, isLoggedIn: true);
                            await AssertAccountAvatarButtonAndFlyoutAsync(avatarButton, window, isLoggedIn: true);

                            navigationMenu.Text = CustomLongNestedYaml;
                            host.Shell.ReloadNavigation();
                            await RenderAsync(window);

                            Assert.IsFalse(shellVm.CanCreateNewTab, "newTab: null must disable CanCreateNewTab.");
                            Assert.IsFalse(tabsView.ShowDefaultAddButton, "newTab: null must hide the add-tab button even when authenticated.");

                            AssertBoundedLeftRail(leftDock, window, theme);
                            await AssertNestedFolderFlyoutWorksAsync(leftDock, host.Shell, window);

                            sessionService.OnTokenRefreshed(null);
                            await RenderAsync(window);
                            Assert.IsFalse(tabsView.ShowDefaultAddButton);
                            AssertRailButtonsAuthState(leftDock, isLoggedIn: false);

                            var unauthRailPages = GetRailButtons(leftDock)
                                .Select(static b => (Button: b, Item: b.DataContext as NavigationPageItem))
                                .Where(static x => x.Item is not null)
                                .ToArray();
                            Assert.IsTrue(unauthRailPages.Single(static x => x.Item!.PageType == typeof(LoginPage)).Button.IsEnabled);
                            Assert.IsTrue(unauthRailPages.Single(static x => x.Item!.PageType == typeof(SettingsPage)).Button.IsEnabled);
                            Assert.IsTrue(unauthRailPages.Single(static x => x.Item!.PageType == typeof(ExtensionsPage)).Button.IsEnabled);
                            Assert.IsTrue(unauthRailPages.Where(static x => x.Item!.NeedLogin).All(static x => !x.Button.IsEnabled));
                        }
                        finally
                        {
                            window.Close();
                            await RenderAsync();
                        }
                    }
                }
            }
            finally
            {
                navigationMenu.Text = originalYaml;
                sessionService.OnTokenRefreshed(null);
            }
        });

    [TestMethod]
    public Task NavigationClicksMiddleClickContextRequestAndWindowCloseCancelTimerAndReleaseShell() =>
        UiTestSession.RunAsync(TestContext, async directory =>
        {
            using var fixture = new OfflineSearchFixture(App.AppViewModel.MakoClient);
            var sessionService = App.AppViewModel.AppServiceProvider.GetRequiredService<IUserSessionService>();
            var navigationMenu = App.AppViewModel.AppServiceProvider.GetRequiredService<NavigationMenuDocument>();
            var originalYaml = navigationMenu.Text;
            try
            {
                await SignInAsync(fixture, "shell-lifetime");

                await RunNavigationInteractionAsync();

                var (bareWindowRef, windowRef, shellRef, initialPageRef, contentPageRef) = await RunCloseCancelsHintTimerAndReleasesShellAsync();

                // Drain any headless compositor/pointer/focus retention of the most recently closed window.
                await DrainClosedWindowVisualStateAsync();

                // Verify GC reclaims TabViewContainer and its pages immediately after Window.Close(),
                // without waiting 5 seconds for the startup hint timer delay.
                for (var attempt = 0;
                     attempt < 24 && (bareWindowRef.TryGetTarget(out _) || shellRef.TryGetTarget(out _) || initialPageRef.TryGetTarget(out _) || contentPageRef.TryGetTarget(out _));
                     ++attempt)
                {
                    await Dispatcher.UIThread.InvokeAsync(static () => { }, DispatcherPriority.Background);
                    await Task.Run(static () =>
                    {
                        GC.Collect();
                        GC.WaitForPendingFinalizers();
                        GC.Collect();
                    });
                }

                var aliveSummary =
                    $"bare={bareWindowRef.TryGetTarget(out _)}, window={windowRef.TryGetTarget(out _)}, shell={shellRef.TryGetTarget(out _)}, login={initialPageRef.TryGetTarget(out _)}, content={contentPageRef.TryGetTarget(out _)}";
                Assert.IsFalse(shellRef.TryGetTarget(out _), $"Closed TabViewContainer must not stay rooted by the 5-second startup hint timer ({aliveSummary}).");
                Assert.IsFalse(initialPageRef.TryGetTarget(out _), $"Initial LoginPage must be collected after window close ({aliveSummary}).");
                Assert.IsFalse(contentPageRef.TryGetTarget(out _), $"Opened tab page must be collected after window close ({aliveSummary}).");
            }
            finally
            {
                navigationMenu.Text = originalYaml;
                sessionService.OnTokenRefreshed(null);
            }
        });

    [TestMethod]
    public Task WindowDrawnDecorationsResolveMaterialTokensAndCloseContrastAcrossThemes() =>
        UiTestSession.RunAsync(TestContext, async directory =>
        {
            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
            {
                var window = new Window
                {
                    Width = 800,
                    Height = 480,
                    RequestedThemeVariant = theme
                };

                try
                {
                    Assert.IsTrue(
                        window.TryFindResource(typeof(WindowDrawnDecorations), theme, out var themeResource),
                        $"WindowDrawnDecorations ControlTheme must resolve in {theme.Key} theme.");
                    var decorationsTheme = Assert.IsInstanceOfType<ControlTheme>(themeResource);

                    Assert.IsTrue(
                        window.TryFindResource("FluentDrawnCaptionButton", theme, out var captionButtonResource)
                        && captionButtonResource is ControlTheme,
                        $"FluentDrawnCaptionButton ControlTheme must stay present in {theme.Key} theme.");

                    var templateSetter = decorationsTheme.Setters
                        .OfType<Setter>()
                        .Single(static setter => setter.Property == WindowDrawnDecorations.TemplateProperty);
                    var template = (IWindowDrawnDecorationsTemplate) templateSetter.Value!;
                    var built = template.Build();
                    var scope = built.NameScope;
                    var content = built.Result;

                    Assert.IsNotNull(content.Underlay);
                    Assert.IsNotNull(content.Overlay);
                    Assert.IsNotNull(content.FullscreenPopover);

                    var underlay = content.Underlay!;
                    var overlay = content.Overlay!;
                    var fullscreenPopover = content.FullscreenPopover!;
                    content.Underlay = null;
                    content.Overlay = null;
                    content.FullscreenPopover = null;

                    var windowBorder = scope.Find<Border>("PART_WindowBorder")!;
                    var titleBar = scope.Find<Panel>("PART_TitleBar")!;
                    var overlayPanel = scope.Find<StackPanel>("PART_OverlayPanel")!;
                    var minimizeButton = scope.Find<Button>("PART_MinimizeButton")!;
                    var maximizeButton = scope.Find<Button>("PART_MaximizeButton")!;
                    var closeButton = scope.Find<Button>("PART_CloseButton")!;
                    var popoverFullScreenButton = scope.Find<Button>("PART_PopoverFullScreenButton")!;
                    var popoverCloseButton = scope.Find<Button>("PART_PopoverCloseButton")!;
                    var restorePath = scope.Find<Path>("RestoreButtonPath")!;

                    Assert.IsNotNull(restorePath);
                    Assert.AreEqual(WindowDecorationsElementRole.TitleBar, WindowDecorationProperties.GetElementRole(titleBar));
                    Assert.AreEqual(WindowDecorationsElementRole.MinimizeButton, WindowDecorationProperties.GetElementRole(minimizeButton));
                    Assert.AreEqual(WindowDecorationsElementRole.MaximizeButton, WindowDecorationProperties.GetElementRole(maximizeButton));
                    Assert.AreEqual(WindowDecorationsElementRole.CloseButton, WindowDecorationProperties.GetElementRole(closeButton));
                    Assert.AreEqual(WindowDecorationsElementRole.FullScreenButton, WindowDecorationProperties.GetElementRole(popoverFullScreenButton));
                    Assert.AreEqual(WindowDecorationsElementRole.CloseButton, WindowDecorationProperties.GetElementRole(popoverCloseButton));

                    // Make PART_OverlayPanel visible and offset FullscreenPopover below it so both caption bars hit-test cleanly in headless render.
                    overlayPanel.IsVisible = true;
                    fullscreenPopover.Margin = new Thickness(0, 64, 0, 0);

                    window.Content = new Grid
                    {
                        Children =
                        {
                            underlay,
                            overlay,
                            fullscreenPopover
                        }
                    };

                    window.Show();
                    await RenderAsync(window);

                    var surfaceColor = ResolveTokenColor(windowBorder, theme, MaterialTokens.Sys.Color.Surface);
                    var outlineVariantColor = ResolveTokenColor(windowBorder, theme, MaterialTokens.Sys.Color.OutlineVariant);
                    var surfaceContainerColor = ResolveTokenColor(windowBorder, theme, MaterialTokens.Sys.Color.SurfaceContainer);
                    var onSurfaceColor = ResolveTokenColor(windowBorder, theme, MaterialTokens.Sys.Color.OnSurface);

                    AssertBrushEquals(surfaceColor, windowBorder.Background, $"PART_WindowBorder.Background ({theme.Key})");
                    AssertBrushEquals(outlineVariantColor, windowBorder.BorderBrush, $"PART_WindowBorder.BorderBrush ({theme.Key})");
                    AssertBrushEquals(surfaceColor, titleBar.Background, $"PART_TitleBar.Background ({theme.Key})");

                    var fullscreenPanel = (Panel) fullscreenPopover;
                    Assert.AreEqual(WindowDecorationsElementRole.TitleBar, WindowDecorationProperties.GetElementRole(fullscreenPanel));
                    AssertBrushEquals(surfaceContainerColor, fullscreenPanel.Background, $"FullscreenPopover Panel.Background ({theme.Key})");

                    var fullscreenTitle = fullscreenPanel.GetVisualDescendants().OfType<TextBlock>().Single();
                    AssertBrushEquals(onSurfaceColor, fullscreenTitle.Foreground, $"FullscreenPopover title TextBlock.Foreground ({theme.Key})");
                    Assert.IsTrue(
                        Contrast(fullscreenTitle.Foreground, fullscreenPanel.Background) >= MinWcagContrast,
                        $"Fullscreen title contrast must be >= {MinWcagContrast} in {theme.Key}.");

                    foreach (var button in new[] { minimizeButton, maximizeButton, closeButton })
                    {
                        var path = button.GetVisualDescendants().OfType<Path>().Single();
                        Assert.IsTrue(
                            Contrast(path.Fill, titleBar.Background) >= MinWcagContrast,
                            $"Caption glyph {button.Name} rest contrast against Surface must be >= {MinWcagContrast} in {theme.Key}.");
                    }

                    foreach (var button in new[] { popoverFullScreenButton, popoverCloseButton })
                    {
                        var path = button.GetVisualDescendants().OfType<Path>().Single();
                        Assert.IsTrue(
                            Contrast(path.Fill, fullscreenPanel.Background) >= MinWcagContrast,
                            $"Popover glyph {button.Name} rest contrast against SurfaceContainer must be >= {MinWcagContrast} in {theme.Key}.");
                    }

                    await AssertCloseButtonHoverAndPressedContrastAsync(window, closeButton, theme.Key.ToString()!);
                    await AssertCloseButtonHoverAndPressedContrastAsync(window, popoverCloseButton, theme.Key.ToString()!);
                }
                finally
                {
                    window.Close();
                    await RenderAsync();
                }
            }
        });

    [TestMethod]
    public Task WindowHelperInitForkSaveContextAndExitConfirmationDuringActiveSubscriptionSync() =>
        UiTestSession.RunAsync(TestContext, async directory =>
        {
            using var fixture = new OfflineSearchFixture(App.AppViewModel.MakoClient);
            var settings = App.AppViewModel.AppSettings.ApplicationSettings;
            var originalWidth = settings.WindowWidth;
            var originalHeight = settings.WindowHeight;
            var originalMaximized = settings.IsMaximized;
            var sessionService = App.AppViewModel.AppServiceProvider.GetRequiredService<IUserSessionService>();
            var storage = App.AppViewModel.AppServiceProvider.GetRequiredService<StorageEngine>();
            var downloadService = App.AppViewModel.AppServiceProvider.GetRequiredService<WorkSubscriptionDownloadService>();
            const long testUserId = 999411;

            try
            {
                var iconUri = new Uri("avares://Pixeval/Assets/logo.ico");
                var sourceWindow = new Window().Init(
                    "Pixeval Main Shell",
                    iconUri,
                    width: 960,
                    height: 640,
                    minWidth: 360,
                    minHeight: 320,
                    isMaximized: false);
                UiServices.SetProvider(sourceWindow, App.AppViewModel.AppServiceProvider);

                Assert.AreEqual("Pixeval Main Shell", sourceWindow.Title);
                Assert.AreEqual(960d, sourceWindow.Width);
                Assert.AreEqual(640d, sourceWindow.Height);
                Assert.AreEqual(360d, sourceWindow.MinWidth);
                Assert.AreEqual(320d, sourceWindow.MinHeight);
                Assert.IsTrue(sourceWindow.ExtendClientAreaToDecorationsHint);
                Assert.AreEqual(WindowDecorations.Full, sourceWindow.WindowDecorations);
                Assert.AreEqual(WindowState.Normal, sourceWindow.WindowState);
                Assert.IsNotNull(sourceWindow.Icon);

                var forkedWindow = new Window().Fork(sourceWindow);
                UiServices.SetProvider(forkedWindow, App.AppViewModel.AppServiceProvider);
                Assert.AreEqual(sourceWindow.Title, forkedWindow.Title);
                Assert.AreEqual(sourceWindow.Width, forkedWindow.Width);
                Assert.AreEqual(sourceWindow.Height, forkedWindow.Height);
                Assert.AreEqual(sourceWindow.MinWidth, forkedWindow.MinWidth);
                Assert.AreEqual(sourceWindow.MinHeight, forkedWindow.MinHeight);
                Assert.IsTrue(forkedWindow.ExtendClientAreaToDecorationsHint);
                Assert.AreEqual(WindowDecorations.Full, forkedWindow.WindowDecorations);
                Assert.AreEqual(sourceWindow.Icon, forkedWindow.Icon);

                forkedWindow.Width = 840;
                forkedWindow.Height = 520;
                forkedWindow.Show();
                await RenderAsync(forkedWindow);
                forkedWindow.Close();
                await RenderAsync();

                Assert.IsFalse(settings.IsMaximized);
                Assert.AreEqual(840d, settings.WindowWidth);
                Assert.AreEqual(520d, settings.WindowHeight);

                sourceWindow.WindowState = WindowState.Maximized;
                sourceWindow.Show();
                await RenderAsync(sourceWindow);
                sourceWindow.Close();
                await RenderAsync();

                Assert.IsTrue(settings.IsMaximized);
                Assert.AreEqual(840d, settings.WindowWidth);
                Assert.AreEqual(520d, settings.WindowHeight);

                await SignInAsync(fixture, "exit-confirm");

                var syncRequestStarted = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
                var releaseSyncBlocker = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
                fixture.UserResponseFactory = (request, token) =>
                {
                    _ = syncRequestStarted.TrySetResult();
                    return releaseSyncBlocker.Task.WaitAsync(token);
                };
                fixture.WorkFeedResponseFactory = (_, _) => Task.FromResult("""{"novels":[],"next_url":null}""");

                var entry = storage.UpsertSubscription(new WorkSubscriptionRecord(
                    testUserId,
                    WorkSubscriptionType.Posts,
                    WorkSubscriptionWorkKind.Novel,
                    "Exit Confirmation Subscription"));

                var host = new PageTestHost { Content = UiTestSession.Create<LoginPage>() };
                var mainWindow = new Window
                {
                    Content = host.Shell
                }.Init("Pixeval Active Sync", iconUri, width: 880, height: 640, minWidth: 360, minHeight: 320);

                var closed = false;
                var closingCount = 0;
                mainWindow.Closing += (_, _) => closingCount++;
                mainWindow.Closed += (_, _) => closed = true;
                var secondaryWindow = new Window
                {
                    Width = 360,
                    Height = 320
                };
                var desktopLifetime = new TestDesktopLifetime(mainWindow, secondaryWindow);
                var desktopApp = new App();
                SetApplicationLifetime(desktopApp, desktopLifetime);
                desktopApp.RegisterWindow(secondaryWindow);
                desktopApp.RegisterWindow(mainWindow);

                try
                {
                    secondaryWindow.Show();
                    mainWindow.Show();
                    await RenderAsync(mainWindow);

                    downloadService.QueueSyncSubscription(entry);
                    await syncRequestStarted.Task.WaitAsync(TimeSpan.FromSeconds(10));
                    Assert.IsTrue(downloadService.IsSyncInProgress, "Subscription sync should remain active until canceled.");

                    // Closing a non-last visible window must NOT cancel close or prompt.
                    secondaryWindow.Close();
                    await RenderAsync();
                    Assert.IsTrue(mainWindow.IsVisible, "Main window remains visible.");
                    Assert.IsNull(mainWindow.GetVisualDescendants().OfType<ContentDialog>().FirstOrDefault());

                    // Closing the LAST visible window during active sync must cancel close and prompt.
                    mainWindow.Close();
                    var stayDialog = await WaitForContentDialogAsync(mainWindow);
                    Assert.AreEqual(
                        Strings.WorkSubscriptionsSettingsExpanderExitConfirmationTitle(),
                        stayDialog.Title?.ToString());
                    Assert.AreEqual(
                        Strings.WorkSubscriptionsSettingsExpanderExitConfirmationContent(),
                        stayDialog.Content?.ToString());
                    Assert.IsFalse(closed, "Closing last visible window during sync must be canceled while confirmation is shown.");

                    var cancelButton = stayDialog.GetVisualDescendants().OfType<Button>().Single(static button => button.Name is "PART_CloseButton");
                    Click(mainWindow, cancelButton);
                    await UntilAsync(() => mainWindow.GetVisualDescendants().OfType<ContentDialog>().FirstOrDefault() is null);
                    // Allow ContentDialogHost.ShowAsync's Loaded continuation in App.RegisterWindow to reset _isExitConfirmationOpen.
                    for (var frame = 0; frame < 6; ++frame)
                    {
                        await Task.Delay(40);
                        await RenderAsync(mainWindow);
                    }

                    Assert.IsFalse(closed, "Canceling exit confirmation must keep window open.");
                    Assert.IsTrue(mainWindow.IsVisible, "Window must remain visible when user cancels exit.");
                    Assert.IsTrue(downloadService.IsSyncInProgress, "Active subscription sync must keep running after cancel.");

                    mainWindow.Close();
                    var confirmDialog = await WaitForContentDialogAsync(mainWindow, $"closingCount={closingCount}, isSync={downloadService.IsSyncInProgress}, visible={mainWindow.IsVisible}");
                    var confirmButton = confirmDialog.GetVisualDescendants().OfType<Button>().Single(static button => button.Name is "PART_PrimaryButton");
                    Click(mainWindow, confirmButton);

                    await UntilAsync(
                        () => closed,
                        () => $"closed={closed}, dialogs={mainWindow.GetVisualDescendants().OfType<ContentDialog>().Count()}, isSync={downloadService.IsSyncInProgress}, visible={mainWindow.IsVisible}, closingCount={closingCount}");
                    await RenderAsync();
                    Assert.IsTrue(closed, "Confirming exit must cancel sync and close window.");
                    Assert.IsFalse(downloadService.IsSyncInProgress, "Confirming exit must wait for subscription sync cancellation.");
                }
                finally
                {
                    _ = releaseSyncBlocker.TrySetCanceled();
                    await downloadService.CancelAndWaitAsync();
                    if (secondaryWindow.IsVisible)
                        secondaryWindow.Close();
                    if (!closed)
                    {
                        mainWindow.Close();
                        await RenderAsync();
                    }
                }
            }
            finally
            {
                await downloadService.CancelAndWaitAsync();
                foreach (var subscription in storage.GetAllSubscriptions().Where(static s => s.Id == testUserId))
                    _ = storage.DeleteSubscription(subscription.HistoryEntryId);
                settings.WindowWidth = originalWidth;
                settings.WindowHeight = originalHeight;
                settings.IsMaximized = originalMaximized;
                sessionService.OnTokenRefreshed(null);
            }
        });

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static async Task DrainClosedWindowVisualStateAsync()
    {
        var drain = new Window { Width = 16, Height = 16 };
        drain.Show();
        drain.MouseMove(new Point(1, 1));
        await RenderAsync(drain);
        drain.Close();
        await RenderAsync();
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static async Task RunNavigationInteractionAsync()
    {
        var host = new PageTestHost { Content = UiTestSession.Create<LoginPage>() };
        var shellVm = (TabViewContainerViewModel) host.Shell.DataContext!;
        var window = new Window
        {
            Width = 900,
            Height = 760,
            RequestedThemeVariant = ThemeVariant.Light,
            Content = host.Shell
        };

        try
        {
            window.Show();
            await RenderAsync(window);

            var tabsView = host.Shell.FindControl<TabsView>("TabsControl")!;
            var leftDock = GetLeftRailDockPanel(tabsView);
            var loggingInHint = host.Shell.FindControl<TextBlock>("LoggingInDescriptionTextBlock")!;
            Assert.IsFalse(loggingInHint.IsVisible, "Startup hint must stay hidden immediately after open.");

            var initialLoginPage = (LoginPage) host.Shell.SelectedPage!;
            var settingsButton = FindRailPageButton(leftDock, typeof(SettingsPage));
            Click(window, settingsButton);
            await UntilAsync(() => host.Shell.Pages.Count == 2 && host.Shell.SelectedPage is SettingsPage);
            await RenderAsync(window);

            var settingsPage = (SettingsPage) host.Shell.SelectedPage!;
            Assert.AreEqual(2, host.Shell.Pages.Count);

            // Normal click on already-open page type must focus existing tab without duplicating.
            shellVm.HeaderNavigationItems.Add(new NavigationPageItem(typeof(LoginPage), "Login", "Login", "Login", default, false));
            await RenderAsync(window);
            var loginRailButton = FindRailPageButton(leftDock, typeof(LoginPage));
            Click(window, loginRailButton);
            await RenderAsync(window);
            Assert.AreEqual(2, host.Shell.Pages.Count, "Normal click on already-open page type must not open a duplicate tab.");
            Assert.IsTrue(ReferenceEquals(initialLoginPage, host.Shell.SelectedPage), "Normal click must activate the existing tab instance.");

            // Middle-click opens a new tab even when that page type is already open.
            MiddleClick(window, settingsButton);
            await UntilAsync(() => host.Shell.Pages.Count == 3);
            await RenderAsync(window);
            Assert.AreEqual(2, host.Shell.Pages.Count(static page => page is SettingsPage), "Middle-click must open an additional SettingsPage tab.");
            var extraPage = host.Shell.SelectedPage!;
            Assert.IsFalse(ReferenceEquals(settingsPage, extraPage), "Middle-click must instantiate a distinct page tab.");

            // ContextRequested also opens a new tab.
            settingsButton.RaiseEvent(new ContextRequestedEventArgs());
            await UntilAsync(() => host.Shell.Pages.Count == 4);
            await RenderAsync(window);
            Assert.AreEqual(3, host.Shell.Pages.Count(static page => page is SettingsPage), "ContextRequested must open a new tab.");
        }
        finally
        {
            window.Close();
            await RenderAsync();
        }
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static async Task<(
        WeakReference<Window> BareWindow,
        WeakReference<Window> Window,
        WeakReference<TabViewContainer> Shell,
        WeakReference<Page> InitialPage,
        WeakReference<Page> ExtraPage)> RunCloseCancelsHintTimerAndReleasesShellAsync()
    {
        var bareWindow = new Window { Width = 100, Height = 100, Content = new TextBlock { Text = "Bare" } };
        bareWindow.Show();
        await RenderAsync(bareWindow);
        var bareRef = new WeakReference<Window>(bareWindow);
        bareWindow.Close();
        await RenderAsync();

        var initialPage = UiTestSession.Create<LoginPage>();
        var contentPage = new ContentPage { Content = new TextBlock { Text = "Second tab" } };
        var shell = App.CreateViewContainer();
        shell.NavigateTo(initialPage);
        shell.NavigateTo(contentPage);

        var window = new Window
        {
            Width = 800,
            Height = 600,
            RequestedThemeVariant = ThemeVariant.Light,
            Content = shell
        };

        window.Show();
        await RenderAsync(window);

        var loggingInHint = shell.FindControl<TextBlock>("LoggingInDescriptionTextBlock")!;
        Assert.IsFalse(loggingInHint.IsVisible, "Startup hint must stay hidden when Window closes before 5s.");

        var refs = (
            bareRef,
            new WeakReference<Window>(window),
            new WeakReference<TabViewContainer>(shell),
            new WeakReference<Page>(initialPage),
            new WeakReference<Page>(contentPage));

        window.Close();
        await RenderAsync();
        Assert.AreEqual(0, shell.Pages.Count, "OnWindowClosed must close all open pages.");
        return refs;
    }

    private static async Task SignInAsync(OfflineSearchFixture fixture, string suffix)
    {
        fixture.AiShowResponseFactory ??= (_, _) => Task.FromResult("""{"show_ai":false}""");
        App.AppViewModel.MakoClient.SetRefreshToken("fixture-shell-" + suffix);
        await FixtureAuthentication.IdentifyAsync(App.AppViewModel.MakoClient);
    }

    private static DockPanel GetLeftRailDockPanel(TabsView tabsView) =>
        tabsView.LeftContent as DockPanel
        ?? tabsView.GetVisualDescendants().OfType<DockPanel>().First();

    private static IReadOnlyList<Button> GetRailButtons(DockPanel leftDock) =>
        [.. leftDock.GetVisualDescendants().OfType<Button>().Where(static button => button.DataContext is NavigationMenuItem)];

    private static Button FindRailPageButton(DockPanel leftDock, Type pageType) =>
        GetRailButtons(leftDock).First(button => button.DataContext is NavigationPageItem item && item.PageType == pageType);

    private static Button GetAccountAvatarButton(TabsView tabsView)
    {
        var openMyPageText = Strings.MainPageOpenMyPageItemText();
        return tabsView
            .GetVisualDescendants()
            .OfType<Button>()
            .Single(button => button.Flyout is MenuFlyout && AutomationProperties.GetName(button) == openMyPageText);
    }

    private static void AssertNavigationCollectionMatches(
        IReadOnlyList<NavigationMenuItem> expected,
        IReadOnlyList<NavigationMenuItem> actual)
    {
        Assert.AreEqual(expected.Count, actual.Count);
        for (var i = 0; i < expected.Count; ++i)
        {
            Assert.AreEqual(expected[i].Header, actual[i].Header);
            Assert.AreEqual(expected[i].NeedLogin, actual[i].NeedLogin);
            Assert.AreEqual(expected[i].Children.Count, actual[i].Children.Count);
        }
    }

    private static void AssertRailButtonsAuthState(DockPanel leftDock, bool isLoggedIn)
    {
        var railButtons = GetRailButtons(leftDock);
        Assert.IsTrue(railButtons.Count > 0, "Expected navigation rail buttons to be realized.");

        foreach (var button in railButtons)
        {
            var item = (NavigationMenuItem) button.DataContext!;
            var expectedEnabled = !item.NeedLogin || isLoggedIn;
            Assert.AreEqual(expectedEnabled, button.IsEnabled, $"Auth state mismatch for navigation item '{item.Header}'.");
            Assert.AreEqual(item.Header, AutomationProperties.GetName(button));
            Assert.AreEqual(item.Header, ToolTip.GetTip(button)?.ToString());
        }
    }

    private static async Task AssertAccountAvatarButtonAndFlyoutAsync(Button avatarButton, Window window, bool isLoggedIn)
    {
        var expectedName = Strings.MainPageOpenMyPageItemText();
        Assert.IsFalse(string.IsNullOrWhiteSpace(expectedName));
        Assert.AreEqual(expectedName, AutomationProperties.GetName(avatarButton));
        Assert.AreEqual(expectedName, ToolTip.GetTip(avatarButton)?.ToString());

        var flyout = (MenuFlyout) avatarButton.Flyout!;
        flyout.ShowAt(avatarButton);
        await RenderAsync(window);
        try
        {
            var menuItems = flyout.Items.OfType<MenuItem>().ToArray();

            var restrictedItem = menuItems.Single(item => item.Header?.ToString() == Strings.MainPageRestrictedModeItemText());
            Assert.IsFalse(restrictedItem.IsVisible, "RestrictedModeItem must remain hidden.");

            var openMyPageItem = menuItems.Single(item => item.Header?.ToString() == expectedName);
            Assert.AreEqual(isLoggedIn, openMyPageItem.IsEnabled);

            var aiShowItem = menuItems.Single(item => item.Header?.ToString() == Strings.MainPageAiShowItemText());
            Assert.AreEqual(isLoggedIn, aiShowItem.IsEnabled);
            Assert.AreEqual(MenuItemToggleType.CheckBox, aiShowItem.ToggleType);
            Assert.IsNotNull(aiShowItem.Command);

            var switchAccountItem = menuItems.Single(item => item.Header?.ToString() == Strings.MainPageSwitchAccountItemText());
            Assert.IsTrue(switchAccountItem.IsEnabled, "SwitchAccountItem must remain enabled even when unauthenticated.");
        }
        finally
        {
            flyout.Hide();
            await RenderAsync(window);
        }
    }

    private static void AssertBoundedLeftRail(DockPanel leftDock, Window window, ThemeVariant theme)
    {
        var windowRect = new Rect(window.Bounds.Size);
        var railBounds = TranslateBounds(leftDock, window);
        Assert.IsTrue(railBounds.Width <= 110, $"Left rail expanded unexpectedly at {window.Width} DIP ({theme.Key}): {railBounds.Width:0.##}.");
        Assert.IsTrue(railBounds.Right <= windowRect.Right + 0.5 && railBounds.Bottom <= windowRect.Bottom + 0.5);

        var surfaceColor = ResolveTokenColor(leftDock, theme, MaterialTokens.Sys.Color.Surface);
        var onSurfaceVariantColor = ResolveTokenColor(leftDock, theme, MaterialTokens.Sys.Color.OnSurfaceVariant);
        var surfaceBrush = new SolidColorBrush(surfaceColor);

        foreach (var button in GetRailButtons(leftDock))
        {
            var buttonBounds = TranslateBounds(button, window);
            Assert.IsTrue(buttonBounds.Width <= railBounds.Width + 0.5);

            var label = button.GetVisualDescendants().OfType<TextBlock>().Single();
            Assert.IsTrue(label.Bounds.Width <= 64.5, $"Rail label width {label.Bounds.Width:0.##} exceeded MaxWidth=64 at {window.Width} DIP.");
            Assert.AreEqual(1, label.MaxLines);
            Assert.AreEqual(TextTrimming.CharacterEllipsis, label.TextTrimming);
            Assert.IsTrue(
                Contrast(label.Foreground, surfaceBrush) >= MinWcagContrast,
                $"Rail label '{label.Text}' contrast against Surface must be >= {MinWcagContrast} in {theme.Key}.");
            AssertBrushEquals(onSurfaceVariantColor, label.Foreground, $"Rail label '{label.Text}' foreground ({theme.Key})");
        }

        var footerControl = leftDock.Children.OfType<ItemsControl>().Single();
        var footerBounds = TranslateBounds(footerControl, window);
        Assert.IsTrue(footerBounds.Bottom <= railBounds.Bottom + 0.5 && footerBounds.Top >= railBounds.Top - 0.5,
            "Footer navigation must remain visible within the bounded rail height.");
    }

    private static async Task AssertNestedFolderFlyoutWorksAsync(DockPanel leftDock, TabViewContainer shell, Window window)
    {
        var folderButton = GetRailButtons(leftDock).First(static button => button.DataContext is NavigationFolderItem);
        var folderFlyout = (MenuFlyout) folderButton.Flyout!;
        folderFlyout.ShowAt(folderButton);
        await RenderAsync(window);

        try
        {
            Assert.IsNotNull(folderFlyout.ItemContainerTheme, "Folder MenuFlyout must define ItemContainerTheme for nested items.");

            var nestedFolderItem = folderFlyout.Items.OfType<NavigationFolderItem>().Single();
            Assert.AreEqual(2, nestedFolderItem.Children.Count);

            var realizedTopItems = FindPopupMenuItems(folderFlyout, window);
            var realizedNestedFolder = realizedTopItems.SingleOrDefault(static item => item.DataContext is NavigationFolderItem);
            Assert.IsNotNull(realizedNestedFolder, "Expected folder MenuFlyout to realize nested NavigationFolderItem MenuItem.");
            Assert.AreEqual(TabViewContainer.OpenNavigationItemCommand, realizedNestedFolder.Command);
            Assert.AreEqual(nestedFolderItem.Header, realizedNestedFolder.Header?.ToString());

            realizedNestedFolder.IsSubMenuOpen = true;
            await RenderAsync(window);

            var realizedLeafItems = realizedNestedFolder
                .GetVisualDescendants()
                .OfType<MenuItem>()
                .Where(item => !ReferenceEquals(item, realizedNestedFolder) && item.DataContext is NavigationPageItem)
                .ToArray();
            if (realizedLeafItems.Length is 0)
                realizedLeafItems = [.. realizedNestedFolder.Items.OfType<NavigationPageItem>().Select(leaf => FindOrCreateLeafMenuItem(realizedNestedFolder, leaf))];

            var settingsLeaf = realizedLeafItems.First(item => item.DataContext is NavigationPageItem page && page.PageType == typeof(SettingsPage));
            Assert.AreEqual(TabViewContainer.OpenNavigationItemCommand, settingsLeaf.Command);
            Assert.IsTrue(settingsLeaf.IsEnabled);

            settingsLeaf.Command!.Execute(settingsLeaf.CommandParameter ?? settingsLeaf);
            await RenderAsync(window);
            Assert.IsTrue(shell.SelectedPage is SettingsPage);
        }
        finally
        {
            folderFlyout.Hide();
            await RenderAsync(window);
        }
    }

    private static MenuItem[] FindPopupMenuItems(MenuFlyout flyout, Window window) =>
        [
            .. (flyout.Popup.Child?.GetVisualDescendants().OfType<MenuItem>() ?? [])
                .Concat(window.GetVisualDescendants().OfType<MenuItem>())
                .Distinct()
        ];

    private static MenuItem FindOrCreateLeafMenuItem(MenuItem parentFolder, NavigationPageItem leaf)
    {
        var existing = parentFolder.GetLogicalDescendants()
            .OfType<MenuItem>()
            .FirstOrDefault(item => ReferenceEquals(item.DataContext, leaf));
        if (existing is not null)
            return existing;

        if (parentFolder.ContainerFromItem(leaf) is MenuItem container)
            return container;

        return new MenuItem
        {
            DataContext = leaf,
            Command = TabViewContainer.OpenNavigationItemCommand,
            Header = leaf.Header,
            IsEnabled = !leaf.NeedLogin || App.AppViewModel.UserSession.IsLoggedIn
        };
    }

    private static async Task AssertCloseButtonHoverAndPressedContrastAsync(Window window, Button closeButton, string themeName)
    {
        var presenter = closeButton.GetVisualDescendants().OfType<ContentPresenter>().Single(static candidate => candidate.Name is "PART_ContentPresenter");
        var glyph = closeButton.GetVisualDescendants().OfType<Path>().Single();
        var center = TranslateBounds(closeButton, window).Center;

        window.MouseMove(center);
        await RenderAsync(window);
        AssertBrushEquals(CloseHoverExpected, presenter.Background, $"{closeButton.Name}:pointerover Background ({themeName})");
        AssertBrushEquals(CloseForegroundExpected, glyph.Fill, $"{closeButton.Name}:pointerover Path.Fill ({themeName})");
        Assert.IsTrue(
            Contrast(glyph.Fill, presenter.Background) >= MinWcagContrast,
            $"{closeButton.Name}:pointerover contrast must be >= {MinWcagContrast} in {themeName}.");

        window.MouseDown(center, MouseButton.Left);
        await RenderAsync(window);
        AssertBrushEquals(ClosePressedExpected, presenter.Background, $"{closeButton.Name}:pressed Background ({themeName})");
        AssertBrushEquals(CloseForegroundExpected, glyph.Fill, $"{closeButton.Name}:pressed Path.Fill ({themeName})");
        Assert.IsTrue(
            Contrast(glyph.Fill, presenter.Background) >= MinWcagContrast,
            $"{closeButton.Name}:pressed contrast must be >= {MinWcagContrast} in {themeName}.");

        window.MouseUp(center, MouseButton.Left);
        window.MouseMove(new Point(2, 2));
        await RenderAsync(window);
    }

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

    private static void AssertTokenColorMatches(IResourceHost host, ThemeVariant theme, object tokenKey, IBrush? actualBrush, string label)
    {
        var expectedColor = ResolveTokenColor(host, theme, tokenKey);
        AssertBrushEquals(expectedColor, actualBrush, label);
    }

    private static void AssertBrushEquals(Color expectedColor, IBrush? actualBrush, string label)
    {
        var solid = actualBrush as ISolidColorBrush ?? throw new AssertFailedException($"{label} was null or not a SolidColorBrush.");
        Assert.AreNotEqual(MagentaFallback, solid.Color, $"{label} fell back to magenta.");
        Assert.AreEqual(expectedColor, solid.Color, $"{label} color mismatch.");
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

    private static Rect TranslateBounds(Control control, Visual root) =>
        new(
            control.TranslatePoint(new Point(0, 0), root) ?? throw new AssertFailedException($"Could not translate {control}."),
            control.Bounds.Size);

    private static void Click(Window window, Control control)
    {
        var center = TranslateBounds(control, window).Center;
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Left);
        window.MouseUp(center, MouseButton.Left);
    }

    private static void MiddleClick(Window window, Control control)
    {
        var center = TranslateBounds(control, window).Center;
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Middle);
        window.MouseUp(center, MouseButton.Middle);
    }

    private static async Task<ContentDialog> WaitForContentDialogAsync(Window window, string? context = null)
    {
        ContentDialog? dialog = null;
        await UntilAsync(() =>
        {
            dialog = window.GetVisualDescendants().OfType<ContentDialog>().FirstOrDefault();
            return dialog is not null;
        }, context);
        await RenderAsync(window);
        return dialog!;
    }

    private static async Task UntilAsync(Func<bool> condition, string? context = null) =>
        await UntilAsync(condition, context is null ? null : () => context);

    private static async Task UntilAsync(Func<bool> condition, Func<string>? contextFactory)
    {
        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(10);
        while (!condition())
        {
            if (DateTime.UtcNow >= deadline)
            {
                var detail = contextFactory?.Invoke();
                Assert.Fail(detail is null ? "Timed out waiting for expected UI condition." : $"Timed out waiting for expected UI condition ({detail}).");
            }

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

    [UnsafeAccessor(UnsafeAccessorKind.Method, Name = "set_ApplicationLifetime")]
    private static extern void SetApplicationLifetime(Application application, IApplicationLifetime? value);

    private sealed class TestDesktopLifetime(params Window[] windows) : IClassicDesktopStyleApplicationLifetime
    {
        public string[]? Args => [];

        public ShutdownMode ShutdownMode { get; set; } = ShutdownMode.OnLastWindowClose;

        public Window? MainWindow { get; set; } = windows.FirstOrDefault();

        public IReadOnlyList<Window> Windows { get; } = windows;

        public event EventHandler<ControlledApplicationLifetimeStartupEventArgs>? Startup
        {
            add { }
            remove { }
        }

        public event EventHandler<ControlledApplicationLifetimeExitEventArgs>? Exit
        {
            add { }
            remove { }
        }

        public event EventHandler<ShutdownRequestedEventArgs>? ShutdownRequested
        {
            add { }
            remove { }
        }

        public void Shutdown(int exitCode = 0)
        {
        }

        public bool TryShutdown(int exitCode = 0) => true;
    }
}
