using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading;
using System.Threading.Channels;
using System.Threading.Tasks;
using System.Web;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Platform;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using ComposeAnimation;
using Mako.Global.Enum;
using Mako.Model;
using Mako.Net.Responses;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.AppManagement;
using Pixeval.AppManagement.Settings;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Viewers;
using Pixeval.Views;
using Pixeval.Views.Capability;
using Pixeval.Views.Download;
using Pixeval.Views.Home;
using Pixeval.Views.Login;
using Pixeval.Views.Search;
using Pixeval.Views.Settings;
using Pixeval.Views.ViewContainers;
using Pixeval.Views.Viewers;
using Pixeval.Views.Work;
using TabView.Avalonia;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class ShellEndToEndWalkthroughTests
{
    private const string SampleImageUri = IllustrationReaderFixture.ImageUri;
    private const string SampleNovelImageUri = NovelReaderFixture.ImageUri;

    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task RuntimeRegistryAndDynamicPagesMountAndCloseCleanlyAcrossThemes() =>
        UiTestSession.RunAsync(TestContext, async testDirectory =>
        {
            PrepareOfflineSupporters();

            var client = App.AppViewModel.MakoClient;
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            ConcurrentQueue<string> runtimeErrors = [];
            logger.Logging += ObserveErrors;

            using var fixture = new OfflineSearchFixture(client);
            ConfigureFullOfflineResponses(fixture);

            var gateFeeds = false;
            var gatedFeedRequests = Channel.CreateUnbounded<PendingFeedRequest>();
            var pendingFeedRequests = new ConcurrentBag<PendingFeedRequest>();

            fixture.WorkFeedResponseFactory = async (request, _) =>
            {
                if (!gateFeeds)
                    return BuildWorkFeedJson(request.RequestUri!);

                var pending = new PendingFeedRequest(request.RequestUri!);
                pendingFeedRequests.Add(pending);
                await gatedFeedRequests.Writer.WriteAsync(pending);
                return await pending.Response.Task;
            };

            try
            {
                var definitions = NavigationPageRegistry.Pages;
                Assert.AreEqual(22, definitions.Count, "Expected 22 registered navigation pages.");

                var nonSidebarTypes = AvaloniaHelper.PageTypeToHeaderMap.Keys
                    .Except(definitions.Select(static d => d.PageType))
                    .ToArray();
                Assert.AreEqual(11, nonSidebarTypes.Length, "Expected 11 non-sidebar pages in PageTypeToHeaderMap.");

                var expectedNonSidebar = new[]
                {
                    typeof(AboutPage),
                    typeof(HelpPage),
                    typeof(WorkRelatedPage),
                    typeof(WorkSearchResultPage),
                    typeof(UserSearchResultPage),
                    typeof(IllustrationViewerPage),
                    typeof(NovelViewerPage),
                    typeof(UserViewerPage),
                    typeof(SeriesViewerPage),
                    typeof(WorkInfoPage),
                    typeof(CommentsPage)
                };
                CollectionAssert.AreEquivalent(expectedNonSidebar, nonSidebarTypes);

                foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    gateFeeds = false;
                    await client.ClearTokenAsync();
                    Assert.IsFalse(PixevalSettings.Instance.IsLoggedIn);

                    var host = new PageTestHost();
                    var window = new Window
                    {
                        Width = 1000,
                        Height = 760,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };

                    try
                    {
                        window.Show();
                        await RenderAsync(window);

                        var tabsView = host.Shell.FindControl<TabsView>("TabsControl")!;
                        var railButtons = tabsView.GetVisualDescendants()
                            .OfType<Button>()
                            .Where(static button => button.DataContext is NavigationMenuItem)
                            .ToArray();
                        Assert.IsNotEmpty(railButtons);
                        foreach (var railButton in railButtons)
                        {
                            var menuItem = (NavigationMenuItem) railButton.DataContext!;
                            Assert.AreEqual(!menuItem.NeedLogin, railButton.IsEnabled,
                                $"Unauthenticated NeedLogin gating mismatch for {menuItem.Header} in {theme.Key}.");
                        }

                        foreach (var definition in definitions)
                        {
                            var expectedNeedLogin = definition.PageType != typeof(LoginPage)
                                && definition.PageType != typeof(ExtensionsPage)
                                && definition.PageType != typeof(SettingsPage);
                            Assert.AreEqual(expectedNeedLogin, definition.NeedLogin,
                                $"Unexpected NeedLogin registration on {definition.Key}.");
                        }

                        foreach (var unauthDefinition in definitions.Where(static d => !d.NeedLogin))
                        {
                            var page = (Page) Activator.CreateInstance(unauthDefinition.PageType)!;
                            host.Shell.NavigateTo(page);
                            await RenderAsync(window);
                            Assert.AreSame(page, host.Shell.SelectedPage);
                            Assert.IsTrue(page.IsLoaded);
                            host.Shell.ClosePage(page);
                            await RenderAsync(window);
                        }

                        await client.SetTokenAsync("fixture-registry-" + theme.Key);
                        await client.ValidateTokenAsync();
                        await RenderAsync(window);
                        Assert.IsTrue(PixevalSettings.Instance.IsLoggedIn);

                        foreach (var railButton in railButtons)
                            Assert.IsTrue(railButton.IsEnabled, "All rail navigation items must enable after login.");

                        foreach (var definition in definitions)
                        {
                            var page = (Page) Activator.CreateInstance(definition.PageType)!;
                            host.Shell.NavigateTo(page);
                            await RenderAsync(window);
                            Assert.AreSame(page, host.Shell.SelectedPage,
                                $"Failed to mount registry page {definition.Key} in {theme.Key}.");
                            Assert.IsTrue(page.IsLoaded,
                                $"Registry page {definition.Key} did not load in {theme.Key}.");
                            host.Shell.ClosePage(page);
                            await RenderAsync(window);
                        }

                        await VerifyDynamicFeedSwitchingAsync(host, window, gatedFeedRequests, () => gateFeeds = true, () => gateFeeds = false);
                        await VerifyDynamicParameterPagesAsync(host, window);

                        var nonSidebarPages = CreateNonSidebarPages();
                        Assert.AreEqual(11, nonSidebarPages.Count);
                        CollectionAssert.AreEquivalent(
                            expectedNonSidebar,
                            nonSidebarPages.Select(static p => p.GetType()).ToArray());

                        foreach (var page in nonSidebarPages)
                        {
                            host.Shell.NavigateTo(page);
                            await RenderAsync(window);
                            Assert.AreSame(page, host.Shell.SelectedPage,
                                $"Failed to select non-sidebar page {page.GetType().Name} in {theme.Key}.");
                            Assert.IsTrue(page.IsLoaded,
                                $"Non-sidebar page {page.GetType().Name} failed to load in {theme.Key}.");
                        }

                        var userViewer = nonSidebarPages.OfType<UserViewerPage>().Single();
                        var userVm = (UserViewerPageViewModel) userViewer.DataContext!;
                        await UntilAsync(() => !userVm.IsLoading && userVm.UserDetail is not null);

                        var seriesViewer = nonSidebarPages.OfType<SeriesViewerPage>().Single();
                        var seriesVm = (SeriesViewerPageViewModel) seriesViewer.DataContext!;
                        await UntilAsync(() => !seriesVm.IsLoading && seriesVm.SeriesDetail is not null);

                        var illustViewer = nonSidebarPages.OfType<IllustrationViewerPage>().Single();
                        var illustVm = (IllustrationViewerPageViewModel) illustViewer.DataContext!;
                        await UntilAsync(() => illustVm.CurrentImage?.CurrentPage?.LoadSuccessfully == true);

                        var novelViewer = nonSidebarPages.OfType<NovelViewerPage>().Single();
                        var novelVm = (NovelViewerPageViewModel) novelViewer.DataContext!;
                        await UntilAsync(() => !novelVm.IsLoading && novelVm.PageCount > 0);

                        await RenderAsync(window);

                        if (theme == ThemeVariant.Light)
                        {
                            host.Shell.CloseAllPages();
                            await RenderAsync(window);
                            Assert.AreEqual(0, host.Shell.Pages.Count);
                            window.Close();
                        }
                        else
                        {
                            window.Close();
                            await RenderAsync();
                            Assert.AreEqual(0, host.Shell.Pages.Count);
                        }
                    }
                    finally
                    {
                        window.Close();
                        gateFeeds = false;
                        foreach (var pending in pendingFeedRequests)
                            _ = pending.Response.TrySetResult("{\"illusts\":[],\"novels\":[],\"next_url\":null}");
                    }
                }

                await Task.Delay(50);
                Dispatcher.UIThread.RunJobs();
                Assert.IsTrue(fixture.UnexpectedRequests.IsEmpty,
                    "Unexpected HTTP requests: " + string.Join(", ", fixture.UnexpectedRequests));
                Assert.IsEmpty(runtimeErrors,
                    "Unhandled dispatcher or animation errors: " + string.Join("; ", runtimeErrors));
            }
            finally
            {
                logger.Logging -= ObserveErrors;
                foreach (var pending in pendingFeedRequests)
                    _ = pending.Response.TrySetCanceled();
                await client.ClearTokenAsync();
            }

            bool ObserveErrors(FileLogger _, LogModel log)
            {
                if (log.Message is "UnhandledException" or "UnobservedTaskException" or nameof(AnimationScope.AnimationFailed))
                    runtimeErrors.Enqueue($"{log.Message}: {log.Exception?.Message ?? "(no exception)"}");
                return false;
            }
        });

    [TestMethod]
    public Task EndToEndShellJourneyAndShortcutNonPreemptionWorkAcrossAllStages() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var client = App.AppViewModel.MakoClient;
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            ConcurrentQueue<string> runtimeErrors = [];
            logger.Logging += ObserveErrors;

            App.AppViewModel.AppSettings.BrowsingExperienceSettings.BrowseMode = BrowseMode.Swipe;
            await client.ClearTokenAsync();

            using var fixture = new OfflineSearchFixture(client);
            ConfigureFullOfflineResponses(fixture);

            fixture.SearchResponseFactory = (request, _) =>
            {
                var uri = request.RequestUri!;
                if (uri.AbsolutePath == "/v1/search/novel")
                {
                    var novels = new[]
                    {
                        NovelReaderFixture.Sample(982001),
                        NovelReaderFixture.Sample(982002)
                    };
                    return Task.FromResult(JsonSerializer.Serialize(new { novels, next_url = (string?) null }));
                }

                var illusts = new[]
                {
                    IllustrationReaderFixture.Sample(981001, 3) with
                    {
                        Title = "Walkthrough Illustration Alpha",
                        Tags = [new Tag { Name = "walkthrough", TranslatedName = "演练" }]
                    },
                    IllustrationReaderFixture.Sample(981002, 2) with
                    {
                        Title = "Walkthrough Illustration Beta",
                        Tags = [new Tag { Name = "walkthrough", TranslatedName = "演练" }]
                    }
                };
                return Task.FromResult(JsonSerializer.Serialize(new { illusts, next_url = (string?) null }));
            };

            var host = new PageTestHost();
            var window = new Window
            {
                Width = 1000,
                Height = 760,
                RequestedThemeVariant = ThemeVariant.Light,
                Content = host.Shell
            };

            try
            {
                await App.OpenInitialPageAsync(host.Shell);
                window.Show();
                await RenderAsync(window);

                // 1. Login -> Home
                var loginPage = Assert.IsInstanceOfType<LoginPage>(host.Shell.SelectedPage);
                var tokenEditor = loginPage.GetVisualDescendants()
                    .OfType<AutoCompleteBox>()
                    .Single()
                    .GetVisualDescendants()
                    .OfType<TextBox>()
                    .Single();
                Assert.IsTrue(tokenEditor.Focus());
                window.KeyTextInput("fixture-walkthrough");
                await RenderAsync(window);

                var loginButton = loginPage.GetVisualDescendants()
                    .OfType<Button>()
                    .Single(button => Equals(button.Content,
                        I18NManager.GetResource(LoginPageResources.RefreshTokenButton.Content)));
                await ActivateButtonAsync(window, loginButton);
                await UntilAsync(() => host.Shell.SelectedPage is HomePage && PixevalSettings.Instance.IsLoggedIn);
                await RenderAsync(window);

                // 2. Home -> Search
                await NavigateViaRailAsync<SearchPage>(window, host.Shell);
                var searchPage = Assert.IsInstanceOfType<SearchPage>(host.Shell.SelectedPage);
                var searchAutoComplete = searchPage.FindControl<AutoCompleteBox>("SearchAutoCompleteBox")!;
                var searchEditor = searchAutoComplete.GetVisualDescendants().OfType<TextBox>().Single();
                Assert.IsTrue(searchEditor.Focus());
                window.KeyTextInput("walkthrough");
                Press(window, Key.Enter, PhysicalKey.Enter);
                await RenderAsync(window);

                // 3. Search -> Work list (WorkFilterAutoSuggestBox typing & arrow keys)
                var workResultPage = Assert.IsInstanceOfType<WorkSearchResultPage>(host.Shell.SelectedPage);
                var workContainer = workResultPage.FindControl<WorkContainer>("WorkContainer")!;
                var workView = workContainer.FindControl<WorkView>("WorkView")!;
                await UntilAsync(() => workView.DataContext is IOperableViewViewModel vm && vm.Source.Count == 2);
                await RenderAsync(window);

                var workViewModel = (IOperableViewViewModel) workView.DataContext!;
                var filterBox = workContainer.FindControl<WorkFilterAutoSuggestBox>("WorkFilterAutoSuggestBox")!;
                var filterAutoComplete = filterBox.GetVisualDescendants().OfType<AutoCompleteBox>().Single();
                var filterEditor = filterAutoComplete.GetVisualDescendants().OfType<TextBox>().Single();
                Assert.IsTrue(filterEditor.Focus());
                window.KeyTextInput("#");
                await RenderAsync(window);
                if (filterAutoComplete.ItemsSource?.Cast<object>().Any() == true)
                    filterAutoComplete.IsDropDownOpen = true;
                await RenderAsync(window);
                Press(window, Key.Down, PhysicalKey.ArrowDown);
                Press(window, Key.Up, PhysicalKey.ArrowUp);
                window.KeyTextInput("walkthrough");
                var caretBeforeArrow = filterEditor.CaretIndex;
                Press(window, Key.Left, PhysicalKey.ArrowLeft);
                Assert.AreEqual(caretBeforeArrow - 1, filterEditor.CaretIndex);
                Press(window, Key.Right, PhysicalKey.ArrowRight);
                Assert.AreEqual(caretBeforeArrow, filterEditor.CaretIndex);
                Press(window, Key.Enter, PhysicalKey.Enter);
                await RenderAsync(window);
                Assert.AreEqual(2, workViewModel.View.Count);
                Assert.AreSame(workResultPage, host.Shell.SelectedPage);

                filterBox.Text = "Alpha";
                Assert.IsTrue(filterEditor.Focus());
                Press(window, Key.Enter, PhysicalKey.Enter);
                await RenderAsync(window);
                Assert.AreEqual(1, workViewModel.View.Count);

                filterBox.Text = "";
                Assert.IsTrue(filterEditor.Focus());
                Press(window, Key.Enter, PhysicalKey.Enter);
                await RenderAsync(window);
                Assert.AreEqual(2, workViewModel.View.Count);

                // 4. Work list -> IllustrationViewerPage (multi-page & multi-work)
                var firstIllustCard = workView.GetVisualDescendants().OfType<IllustrationItem>().First();
                await ActivateControlAsync(window, firstIllustCard, Key.Enter, PhysicalKey.Enter);
                var illustPage = Assert.IsInstanceOfType<IllustrationViewerPage>(host.Shell.SelectedPage);
                var illustModel = (IllustrationViewerPageViewModel) illustPage.DataContext!;
                await UntilAsync(() => illustModel.CurrentImage?.CurrentPage?.LoadSuccessfully == true);
                await RenderAsync(window);
                Assert.AreEqual(2, illustModel.WorkCount);
                Assert.AreEqual(3, illustModel.PageCount);
                Assert.AreEqual(0, illustModel.CurrentWorkIndex);
                Assert.AreEqual(0, illustModel.CurrentPageIndex);

                var infoPane = illustPage.GetVisualDescendants().OfType<IllustrationViewerInfoPane>().Single();
                if (!infoPane.IsDocked)
                {
                    var expandInfoButton = infoPane.FindControl<Button>("ToggleInformationButton")!;
                    await ActivateButtonAsync(window, expandInfoButton);
                }
                var floatingPane = illustPage.FindControl<FloatingPaneView>("EntryViewerFloatingPaneView")!;
                await UntilAsync(() => Math.Abs(floatingPane.DockProgress - 1) < 0.001);

                var infoTabs = infoPane.FindControl<TabbedPage>("TabbedPageSection")!;
                infoTabs.SelectedIndex = 1; // CommentsPage
                await RenderAsync(window);
                var illustCommentsPage = Assert.IsInstanceOfType<CommentsPage>(infoTabs.SelectedPage);
                await UntilAsync(() => illustCommentsPage.IsLoaded
                    && illustCommentsPage.GetVisualDescendants().OfType<TextBox>().Any(static tb => tb.Name is "ReplyContentTextBox" && tb.IsEffectivelyVisible));

                var illustReplyBox = illustCommentsPage.GetVisualDescendants()
                    .OfType<TextBox>()
                    .Single(static tb => tb.Name is "ReplyContentTextBox");
                Assert.IsTrue(illustReplyBox.Focus());
                window.KeyTextInput("草稿评论");
                await RenderAsync(window);
                Assert.AreEqual("草稿评论", illustReplyBox.Text);

                illustReplyBox.CaretIndex = 0;
                Press(window, Key.Left, PhysicalKey.ArrowLeft);
                illustReplyBox.CaretIndex = illustReplyBox.Text!.Length;
                Press(window, Key.Right, PhysicalKey.ArrowRight);
                Press(window, Key.Up, PhysicalKey.ArrowUp);
                Press(window, Key.Down, PhysicalKey.ArrowDown);
                Press(window, Key.Space, PhysicalKey.Space);
                await RenderAsync(window);
                Assert.AreEqual(0, illustModel.CurrentPageIndex, "Left/Right/Space in PixivReplyBar must not change illustration page.");
                Assert.AreEqual(0, illustModel.CurrentWorkIndex, "Up/Down in PixivReplyBar must not change illustration work.");
                Assert.AreEqual("草稿评论", illustReplyBox.Text, "Comment draft text must remain intact.");

                // Focus PagePreviewSlider and confirm Right & Down DO advance page and work.
                var slider = illustPage.GetVisualDescendants().OfType<PagePreviewSlider>().Single();
                Assert.IsTrue(slider.Focus(NavigationMethod.Tab));
                await RenderAsync(window);
                Press(window, Key.Right, PhysicalKey.ArrowRight);
                await RenderAsync(window);
                Assert.AreEqual(1, illustModel.CurrentPageIndex, "Right on PagePreviewSlider must advance page.");
                Assert.AreEqual(0, illustModel.CurrentWorkIndex);

                Press(window, Key.Down, PhysicalKey.ArrowDown);
                await UntilAsync(() => illustModel.CurrentWorkIndex == 1
                    && illustModel.CurrentImage?.CurrentPage?.LoadSuccessfully == true);
                await RenderAsync(window);
                Assert.AreEqual(1, illustModel.CurrentWorkIndex, "Down must advance to the next illustration work.");

                // 5. Return to Work list -> switch to Novel -> NovelViewerPage
                host.Shell.ClosePage(illustPage);
                host.Shell.SelectPage(workResultPage);
                await RenderAsync(window);
                Assert.AreSame(workResultPage, host.Shell.SelectedPage);

                var typeCombo = workResultPage.FindControl<SymbolComboBox>("SimpleWorkTypeComboBox")!;
                typeCombo.SelectedValue = SimpleWorkType.Novel;
                await UntilAsync(() => workView.DataContext is IOperableViewViewModel vm
                    && vm.Source.Count == 2
                    && workView.GetVisualDescendants().OfType<NovelItem>().Any());
                await RenderAsync(window);

                var firstNovelCard = workView.GetVisualDescendants().OfType<NovelItem>().First();
                await ActivateControlAsync(window, firstNovelCard, Key.Enter, PhysicalKey.Enter);
                var novelPage = Assert.IsInstanceOfType<NovelViewerPage>(host.Shell.SelectedPage);
                var novelModel = (NovelViewerPageViewModel) novelPage.DataContext!;
                await UntilAsync(() => !novelModel.IsLoading && novelModel.PageCount == 3);
                await RenderAsync(window);
                Assert.AreEqual(2, novelModel.WorkCount);
                Assert.AreEqual(0, novelModel.CurrentWorkIndex);
                Assert.AreEqual(0, novelModel.CurrentPageIndex);

                var splitView = novelPage.FindControl<SplitView>("InfoSplitView")!;
                if (!splitView.IsPaneOpen)
                {
                    var infoToggle = novelPage.FindControl<CommandBarToggleButton>("InformationButton")!;
                    await ActivateButtonAsync(window, infoToggle);
                }
                await UntilAsync(() => splitView.IsPaneOpen);
                await RenderAsync(window);

                var novelPaneTabs = ((Visual) splitView.Pane!).GetVisualDescendants().OfType<TabbedPage>().Single();
                novelPaneTabs.SelectedIndex = 1; // CommentsPage
                await RenderAsync(window);
                var novelCommentsPage = Assert.IsInstanceOfType<CommentsPage>(novelPaneTabs.SelectedPage);
                await UntilAsync(() => novelCommentsPage.IsLoaded
                    && novelCommentsPage.GetVisualDescendants().OfType<TextBox>().Any(static tb => tb.Name is "ReplyContentTextBox" && tb.IsEffectivelyVisible));

                var novelReplyBox = novelCommentsPage.GetVisualDescendants()
                    .OfType<TextBox>()
                    .Single(static tb => tb.Name is "ReplyContentTextBox");
                Assert.IsTrue(novelReplyBox.Focus());
                window.KeyTextInput("小说草稿");
                await RenderAsync(window);

                novelReplyBox.CaretIndex = 0;
                Press(window, Key.Left, PhysicalKey.ArrowLeft);
                novelReplyBox.CaretIndex = novelReplyBox.Text!.Length;
                Press(window, Key.Right, PhysicalKey.ArrowRight);
                Press(window, Key.Up, PhysicalKey.ArrowUp);
                Press(window, Key.Down, PhysicalKey.ArrowDown);
                await RenderAsync(window);
                Assert.AreEqual(0, novelModel.CurrentPageIndex, "Left/Right in novel CommentsPage must not turn novel page.");
                Assert.AreEqual(0, novelModel.CurrentWorkIndex, "Up/Down in novel CommentsPage must not switch novel.");
                Assert.AreEqual("小说草稿", novelReplyBox.Text);

                novelPaneTabs.SelectedIndex = 3; // SettingsSubView
                await RenderAsync(window);
                var novelSettingsView = Assert.IsInstanceOfType<SettingsSubView>(novelPaneTabs.SelectedPage);
                await UntilAsync(() => novelSettingsView.IsLoaded
                    && novelSettingsView.GetVisualDescendants().OfType<NumericUpDown>().Any());
                var fontSizeNumeric = novelSettingsView.GetVisualDescendants()
                    .OfType<NumericUpDown>()
                    .Single(static control => control.DataContext is ISettingsEntry { Token: nameof(NovelSettingsGroup.NovelFontSize) });
                fontSizeNumeric.BringIntoView();
                await RenderAsync(window);
                var numericEditor = fontSizeNumeric.GetVisualDescendants().OfType<TextBox>().Single();
                Assert.IsTrue(numericEditor.Focus());
                numericEditor.CaretIndex = 0;
                Press(window, Key.Left, PhysicalKey.ArrowLeft);
                numericEditor.CaretIndex = numericEditor.Text?.Length ?? 0;
                Press(window, Key.Right, PhysicalKey.ArrowRight);
                Press(window, Key.Up, PhysicalKey.ArrowUp);
                Press(window, Key.Down, PhysicalKey.ArrowDown);
                await RenderAsync(window);
                Assert.AreEqual(0, novelModel.CurrentPageIndex, "Left/Right in NumericUpDown must not turn novel page.");
                Assert.AreEqual(0, novelModel.CurrentWorkIndex, "Up/Down in NumericUpDown must not switch novel.");

                // ContentDialog Escape closes only the dialog without closing/switching tabs.
                var tabsBeforeDialog = host.Shell.Pages.Count;
                var selectedBeforeDialog = host.Shell.SelectedPage;
                var dialogTask = host.Shell.CreateOkCancelAsync("确认 / Confirm", "Walkthrough Escape contract");
                await RenderAsync(window);
                Assert.AreEqual(1, window.GetVisualDescendants().OfType<ContentDialog>().Count());
                Press(window, Key.Escape, PhysicalKey.Escape);
                var dialogResult = await dialogTask.WaitAsync(TimeSpan.FromSeconds(3));
                await RenderAsync(window);
                Assert.AreEqual(ContentDialogResult.Close, dialogResult);
                Assert.IsEmpty(window.GetVisualDescendants().OfType<ContentDialog>());
                Assert.AreEqual(tabsBeforeDialog, host.Shell.Pages.Count);
                Assert.AreSame(selectedBeforeDialog, host.Shell.SelectedPage);

                // 6. DownloadPage -> SettingsPage -> Clean window close
                await NavigateViaRailAsync<DownloadPage>(window, host.Shell);
                Assert.IsInstanceOfType<DownloadPage>(host.Shell.SelectedPage);

                await NavigateViaRailAsync<SettingsPage>(window, host.Shell);
                Assert.IsInstanceOfType<SettingsPage>(host.Shell.SelectedPage);

                window.Close();
                await RenderAsync();
                Assert.AreEqual(0, host.Shell.Pages.Count);

                await Task.Delay(50);
                Dispatcher.UIThread.RunJobs();
                Assert.IsTrue(fixture.UnexpectedRequests.IsEmpty,
                    "Unexpected HTTP requests: " + string.Join(", ", fixture.UnexpectedRequests));
                Assert.IsEmpty(runtimeErrors,
                    "Unhandled dispatcher or animation errors: " + string.Join("; ", runtimeErrors));
            }
            finally
            {
                window.Close();
                logger.Logging -= ObserveErrors;
                await client.ClearTokenAsync();
            }

            bool ObserveErrors(FileLogger _, LogModel log)
            {
                if (log.Message is "UnhandledException" or "UnobservedTaskException" or nameof(AnimationScope.AnimationFailed))
                    runtimeErrors.Enqueue($"{log.Message}: {log.Exception?.Message ?? "(no exception)"}");
                return false;
            }
        });

    private static async Task VerifyDynamicFeedSwitchingAsync(
        PageTestHost host,
        Window window,
        Channel<PendingFeedRequest> gatedRequests,
        Action enableGate,
        Action disableGate)
    {
        enableGate();
        try
        {
            var recommended = new WorkRecommendedPage(WorkType.Illustration);
            var workContainer = recommended.FindControl<WorkContainer>("WorkContainer")!;
            var workView = workContainer.FindControl<WorkView>("WorkView")!;
            var typeCombo = recommended.FindControl<SymbolComboBox>("WorkTypeComboBox")!;

            host.Shell.NavigateTo(recommended);
            var initial = await NextFeedAsync(gatedRequests);
            Assert.IsTrue(initial.Uri.AbsolutePath.Contains("illust", StringComparison.Ordinal));
            initial.Response.SetResult(BuildIllustListJson([910001]));
            await UntilAsync(() => workView.DataContext is IOperableViewViewModel vm && vm.Source.Count == 1);
            await RenderAsync(window);

            // Switch to Novel and hold the response so it completes AFTER switching back to Illustration.
            typeCombo.SelectedValue = WorkType.Novel;
            var staleNovel = await NextFeedAsync(gatedRequests);
            Assert.IsTrue(staleNovel.Uri.AbsolutePath.Contains("novel", StringComparison.Ordinal));
            var staleNovelSource = ((IOperableViewViewModel) workView.DataContext!).Source;

            typeCombo.SelectedValue = WorkType.Illustration;
            Assert.AreNotSame(staleNovelSource, ((IOperableViewViewModel) workView.DataContext!).Source);
            staleNovel.Response.SetResult(BuildNovelListJson([919999], "https://app-api.pixiv.net/m3e/feed-next?stale=1"));
            var freshIllust = await NextFeedAsync(gatedRequests);
            Assert.IsTrue(freshIllust.Uri.AbsolutePath.Contains("illust", StringComparison.Ordinal));

            await RenderAsync(window);
            freshIllust.Response.SetResult(BuildIllustListJson([910002]));
            await UntilAsync(() => workView.DataContext is IOperableViewViewModel vm
                && vm.Source.Count == 1
                && vm.Source.First().Entry.Id == "910002");
            Assert.AreEqual(0, staleNovelSource.Count, "Stale novel source must stay empty after replacement.");
            Assert.IsFalse(gatedRequests.Reader.TryPeek(out _), "Stale next_url must never be requested.");

            // Trigger two refreshes back-to-back and verify the stale refresh cannot overwrite the fresh refresh.
            await TriggerWorkContainerRefreshAsync(window, workContainer);
            var staleRefresh = await NextFeedAsync(gatedRequests);
            var staleRefreshSource = ((IOperableViewViewModel) workView.DataContext!).Source;
            await TriggerWorkContainerRefreshAsync(window, workContainer);
            Assert.AreNotSame(staleRefreshSource, ((IOperableViewViewModel) workView.DataContext!).Source);
            staleRefresh.Response.SetResult(BuildIllustListJson([919998], "https://app-api.pixiv.net/m3e/feed-next?stale=2"));
            var freshRefresh = await NextFeedAsync(gatedRequests);

            await RenderAsync(window);
            freshRefresh.Response.SetResult(BuildIllustListJson([910003]));
            await UntilAsync(() => workView.DataContext is IOperableViewViewModel vm
                && vm.Source.Count == 1
                && vm.Source.First().Entry.Id == "910003");
            Assert.AreEqual(0, staleRefreshSource.Count, "Stale refresh source must stay empty after replacement.");
            Assert.IsFalse(gatedRequests.Reader.TryPeek(out _), "Stale refresh next_url must never be requested.");

            host.Shell.ClosePage(recommended);
            await RenderAsync(window);
        }
        finally
        {
            disableGate();
        }
    }

    private static async Task VerifyDynamicParameterPagesAsync(PageTestHost host, Window window)
    {
        var following = new WorkFollowingPage(SimpleWorkType.Illustration, PrivacyPolicy.Public);
        host.Shell.NavigateTo(following);
        await RenderAsync(window);
        following.FindControl<SymbolComboBox>("PrivacyPolicyComboBox")!.SelectedValue = PrivacyPolicy.Private;
        following.FindControl<SymbolComboBox>("SimpleWorkTypeComboBox")!.SelectedValue = SimpleWorkType.Novel;
        await RenderAsync(window);
        host.Shell.ClosePage(following);

        var ranking = new WorkRankingPage(SimpleWorkType.Illustration, RankOption.Day, WorkRankingPage.MaxDate);
        host.Shell.NavigateTo(ranking);
        await RenderAsync(window);
        ranking.FindControl<SymbolComboBox>("SimpleWorkTypeComboBox")!.SelectedValue = SimpleWorkType.Novel;
        await RenderAsync(window);
        host.Shell.ClosePage(ranking);

        var bookmarks = new WorkBookmarksPage(PixevalSettings.Me, SimpleWorkType.Illustration, PrivacyPolicy.Public);
        host.Shell.NavigateTo(bookmarks);
        await RenderAsync(window);
        bookmarks.FindControl<SymbolComboBox>("SimpleWorkTypeComboBox")!.SelectedValue = SimpleWorkType.Novel;
        bookmarks.FindControl<SymbolComboBox>("PrivacyPolicyComboBox")!.SelectedValue = PrivacyPolicy.Private;
        await RenderAsync(window);
        host.Shell.ClosePage(bookmarks);

        var series = new SeriesPage();
        host.Shell.NavigateTo(series);
        await RenderAsync(window);
        series.FindControl<SymbolComboBox>("SimpleWorkTypeComboBox")!.SelectedValue = SimpleWorkType.Novel;
        await RenderAsync(window);
        host.Shell.ClosePage(series);
        await RenderAsync(window);
    }

    private static List<Page> CreateNonSidebarPages()
    {
        var illustSample = IllustrationReaderFixture.Sample(990001, 2);
        var novelSample = NovelReaderFixture.Sample(990002);
        return
        [
            new AboutPage(),
            new HelpPage(),
            new WorkRelatedPage(990001, SimpleWorkType.Illustration),
            new WorkSearchResultPage("walkthrough-query", SimpleWorkType.Illustration),
            new UserSearchResultPage("walkthrough-user"),
            new IllustrationViewerPage(new IllustrationViewerPageViewModel(new IllustrationItemViewModel(illustSample), false)),
            new NovelViewerPage(new NovelViewerPageViewModel(new NovelItemViewModel(novelSample), false)),
            new UserViewerPage(new UserViewerPageViewModel(900007)),
            new SeriesViewerPage(new SeriesViewerPageViewModel(SimpleWorkType.Illustration, 994007)),
            new WorkInfoPage(illustSample),
            new CommentsPage(new CommentsViewViewModel(SimpleWorkType.Illustration, 990001))
        ];
    }

    private static void ConfigureFullOfflineResponses(OfflineSearchFixture fixture)
    {
        using var asset = AssetLoader.Open(new Uri("avares://Pixeval/Assets/Platforms/pixiv.png"));
        using var buffer = new MemoryStream();
        asset.CopyTo(buffer);
        var png = buffer.ToArray();
        fixture.ImageResponses[SampleImageUri] = png;
        fixture.ImageResponses[SampleNovelImageUri] = png;

        fixture.WorkFeedResponseFactory = (request, _) => Task.FromResult(BuildWorkFeedJson(request.RequestUri!));
        fixture.RankingResponseFactory = uri => uri.AbsolutePath.Contains("novel", StringComparison.Ordinal)
            ? "{\"novels\":[],\"next_url\":null}"
            : "{\"illusts\":[],\"next_url\":null}";
        fixture.BookmarkResponseFactory = (request, _) => Task.FromResult(
            request.RequestUri!.AbsolutePath.EndsWith("/bookmark/detail", StringComparison.Ordinal)
                ? "{\"bookmark_detail\":{\"is_bookmarked\":false,\"restrict\":\"public\",\"tags\":[]}}"
                : "{\"bookmark_tags\":[],\"next_url\":null}");
        fixture.BookmarkWorksResponseFactory = (request, _) => Task.FromResult(
            request.RequestUri!.AbsolutePath.EndsWith("novel", StringComparison.Ordinal)
                ? "{\"novels\":[],\"next_url\":null}"
                : "{\"illusts\":[],\"next_url\":null}");
        fixture.SpotlightResponseFactory = (_, _) => Task.FromResult("{\"spotlight_articles\":[],\"next_url\":null}");
        fixture.RelatedResponseFactory = (request, _) => Task.FromResult(
            request.RequestUri!.AbsolutePath.Contains("novel", StringComparison.Ordinal)
                ? "{\"novels\":[],\"next_url\":null}"
                : "{\"illusts\":[],\"next_url\":null}");
        fixture.CommentResponseFactory = (_, _) => Task.FromResult("{\"comments\":[],\"next_url\":null}");
        fixture.WorkCardResponseFactory = (request, _) =>
        {
            if (request.RequestUri!.AbsolutePath == "/webview/v2/novel")
            {
                var id = long.Parse(HttpUtility.ParseQueryString(request.RequestUri.Query)["id"]!);
                return Task.FromResult(NovelReaderFixture.Html(id, "First page[newpage]Second page[newpage]Third page"));
            }

            return Task.FromResult("{}");
        };
        fixture.ArtworkDetailResponseFactory = (request, _) =>
        {
            var query = HttpUtility.ParseQueryString(request.RequestUri!.Query);
            if (request.RequestUri.AbsolutePath == "/v2/novel/detail")
            {
                var id = long.Parse(query["novel_id"]!);
                return Task.FromResult(JsonSerializer.Serialize(new { novel = NovelReaderFixture.Sample(id) }));
            }

            var illustId = long.Parse(query["illust_id"]!);
            return Task.FromResult("{\"illust\":" + IllustrationReaderFixture.Sample(illustId, 2).Serialize() + "}");
        };
        fixture.UserResponseFactory = (request, _) =>
        {
            if (request.RequestUri!.AbsolutePath == "/v1/user/detail")
            {
                var id = long.Parse(HttpUtility.ParseQueryString(request.RequestUri.Query)["user_id"]!);
                return Task.FromResult(JsonSerializer.Serialize(CreateSampleUserDetail(id)));
            }

            return Task.FromResult("{\"user_previews\":[],\"next_url\":null}");
        };
        fixture.SeriesResponseFactory = (request, token) =>
        {
            var path = request.RequestUri!.AbsolutePath;
            if (path is "/v1/illust/series" or "/v2/novel/series")
            {
                var isNovel = path == "/v2/novel/series";
                var id = long.Parse(HttpUtility.ParseQueryString(request.RequestUri.Query)[isNovel ? "series_id" : "illust_series_id"]!);
                return Task.FromResult(BuildSeriesDetailJson(id, isNovel));
            }

            // OfflineSearchFixture routes detail endpoints to SeriesResponseFactory first when set.
            if (path == "/v1/user/detail")
                return fixture.UserResponseFactory!(request, token);

            if (path is "/v1/illust/detail" or "/v2/novel/detail")
                return fixture.ArtworkDetailResponseFactory!(request, token);

            if (path is "/v1/watchlist/manga" or "/v1/watchlist/novel")
                return Task.FromResult("{\"series\":[],\"next_url\":null}");

            return Task.FromResult("{\"illusts\":[],\"novels\":[],\"next_url\":null}");
        };
    }

    private static string BuildWorkFeedJson(Uri uri) =>
        uri.AbsolutePath.Contains("novel", StringComparison.Ordinal)
            ? "{\"novels\":[],\"next_url\":null}"
            : "{\"illusts\":[],\"next_url\":null}";

    private static string BuildIllustListJson(IEnumerable<long> ids, string? nextUrl = null) =>
        JsonSerializer.Serialize(new
        {
            illusts = ids.Select(id => IllustrationReaderFixture.Sample(id, 1)).ToArray(),
            next_url = nextUrl
        });

    private static string BuildNovelListJson(IEnumerable<long> ids, string? nextUrl = null) =>
        JsonSerializer.Serialize(new
        {
            novels = ids.Select(NovelReaderFixture.Sample).ToArray(),
            next_url = nextUrl
        });

    private static SingleUserResponse CreateSampleUserDetail(long userId) => SingleUserResponse.CreateDefault() with
    {
        UserEntity = SingleUserInfo.CreateDefault() with
        {
            Id = userId,
            Name = "Fixture User " + userId,
            Description = "Offline fixture user bio",
            ProfileImageUrls = new() { Medium = SampleImageUri }
        },
        UserProfile = Profile.CreateDefault() with
        {
            TotalFollowUsers = 10,
            TotalMyPixivUsers = 2,
            TotalIllustrations = 5,
            TotalManga = 1,
            TotalNovels = 2,
            TotalNovelSeries = 1,
            BackgroundImageUrl = SampleImageUri,
            IsPremium = true
        }
    };

    private static string BuildSeriesDetailJson(long seriesId, bool isNovel)
    {
        var user = UserInfo.CreateDefault() with
        {
            Id = 900007,
            Name = "Fixture series author",
            ProfileImageUrls = new() { Medium = SampleImageUri }
        };
        var image = IllustrationReaderFixture.Sample(994008, 1) with { User = user };
        var novel = NovelReaderFixture.Sample(994008) with { User = user };
        return isNovel
            ? JsonSerializer.Serialize(new
            {
                novel_series_detail = NovelSeriesDetail.CreateDefault() with
                {
                    Id = seriesId,
                    Title = "Fixture Novel Series",
                    Caption = "Offline novel series caption",
                    User = user,
                    ContentCount = 1
                },
                novel_series_first_novel = novel,
                novel_series_latest_novel = novel,
                novels = new[] { novel },
                next_url = (string?) null
            })
            : JsonSerializer.Serialize(new
            {
                illust_series_detail = MangaSeriesDetail.CreateDefault() with
                {
                    Id = seriesId,
                    Title = "Fixture Manga Series",
                    Caption = "Offline manga series caption",
                    User = user,
                    SeriesWorkCount = 1,
                    CoverImageUrls = new() { Medium = SampleImageUri }
                },
                illust_series_first_illust = image,
                illusts = new[] { image },
                next_url = (string?) null
            });
    }

    private static void PrepareOfflineSupporters()
    {
        using var source = AssetLoader.Open(new Uri("avares://Pixeval/Assets/Platforms/pixiv.png"));
        using var bytes = new MemoryStream();
        source.CopyTo(bytes);
        var pngBytes = bytes.ToArray();

        foreach (var basePath in new[]
                 {
                     Supporter.BasePath,
                     Path.Combine(AppInfo.CacheFolder, "GitHubSupporters")
                 }.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            _ = Directory.CreateDirectory(basePath);
            File.WriteAllText(
                Path.Combine(basePath, "github-supporters.json"),
                "[" + string.Join(',', Enumerable.Repeat("{}", Supporter.Supporters.Length)) + "]");
            foreach (var supporter in Supporter.Supporters)
            {
                supporter.ProfileUri = new Uri("https://github.com/" + supporter.Name);
                File.WriteAllBytes(Path.Combine(basePath, supporter.Name + ".png"), pngBytes);
            }
        }
    }

    private static async Task NavigateViaRailAsync<TPage>(Window window, TabViewContainer shell) where TPage : Page
    {
        var button = shell.GetVisualDescendants()
            .OfType<Button>()
            .First(b => b.DataContext is NavigationPageItem item && item.PageType == typeof(TPage));
        await ActivateButtonAsync(window, button);
        await UntilAsync(() => shell.SelectedPage is TPage);
        await RenderAsync(window);
    }

    private static async Task TriggerWorkContainerRefreshAsync(Window window, WorkContainer workContainer)
    {
        var rightBar = workContainer.FindControl<CommandBar>("RightToolBar")!;
        var refresh = workContainer.FindControl<CommandBarButton>("RefreshButton")!;
        if (refresh.IsInOverflow && !rightBar.IsOpen)
        {
            var overflow = rightBar.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_OverflowButton");
            Assert.IsTrue(overflow.Focus(NavigationMethod.Tab));
            Press(window, Key.Enter, PhysicalKey.Enter);
            await RenderAsync(window);
        }

        Assert.IsTrue(refresh.Focus(NavigationMethod.Tab));
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
    }

    private static async Task ActivateButtonAsync(Window window, Button button)
    {
        button.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(button.IsEffectivelyVisible && button.IsEffectivelyEnabled,
            $"Button {button.Name ?? button.Content?.ToString()} is not interactive.");
        Assert.IsTrue(button.Focus(NavigationMethod.Tab),
            $"Button {button.Name ?? button.Content?.ToString()} did not accept focus.");
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
    }

    private static async Task ActivateControlAsync(Window window, Control control, Key key, PhysicalKey physicalKey)
    {
        control.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(control.Focus(NavigationMethod.Tab),
            $"Control {control.GetType().Name} did not accept focus.");
        Press(window, key, physicalKey);
        await RenderAsync(window);
    }

    private static void Press(Window window, Key key, PhysicalKey physicalKey)
    {
        window.KeyPress(key, RawInputModifiers.None, physicalKey, null);
        window.KeyRelease(key, RawInputModifiers.None, physicalKey, null);
    }

    private static Task<PendingFeedRequest> NextFeedAsync(Channel<PendingFeedRequest> channel) =>
        channel.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(10));

    private static async Task UntilAsync(Func<bool> condition)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);
        while (!condition())
        {
            if (DateTime.UtcNow > deadline)
                throw new TimeoutException("Timed out waiting for shell walkthrough condition.");
            await Task.Delay(20);
            Dispatcher.UIThread.RunJobs();
        }
    }

    private static async Task RenderAsync(Window? window = null)
    {
        window?.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        await Task.Delay(100);
        window?.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
    }

    private sealed class PendingFeedRequest(Uri uri)
    {
        internal Uri Uri { get; } = uri;
        internal TaskCompletionSource<string> Response { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
    }
}
