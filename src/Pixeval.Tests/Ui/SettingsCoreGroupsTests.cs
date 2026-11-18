using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Globalization;
using System.Linq;
using System.Net.Http;
using System.Text.Json;
using System.Threading;
using System.Threading.Channels;
using System.Threading.Tasks;
using System.Web;
using AutoSettingsPage;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.VisualTree;
using CommunityToolkit.Avalonia.Controls;
using Material3Expressive.Components;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Common;
using Pixeval.Common.Logging;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Mako;
using Pixeval.Pixiv;
using Pixeval.Services.Core;
using Pixeval.Storage;
using Pixeval.ViewModels.Settings;
using Pixeval.Views.Settings;
using SmoothScroll.Avalonia.Controls;
using static Pixeval.Tests.Ui.NovelReaderValidation;
using InfoBar = Pixeval.Controls.InfoBar;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class SettingsCoreGroupsTests
{
    private const string LongBlockedUserName = "超长屏蔽用户名称 Very Long Blocked User Display Name ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789";

    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task ApplicationSettingsGroupCoversControlsThemeFontBoundsAndYamlRoundTrip() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var logger = App.Services!.GetRequiredService<FileLogger>();
            var originalMonospace = Application.Current!.Resources["PixevalMonospaceFontFamily"];

            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
            {
                foreach (var width in new[] { 360d, 1000d })
                {
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window
                    {
                        Width = width,
                        Height = 800,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);

                        AssertLocalGroupBaseline(vm);

                        var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        var appGroup = vm.LocalGroups[0];
                        Assert.AreEqual(5, appGroup.Count);
                        await OpenGroupAsync(window, settingsPage, mainView, appGroup);
                        var subView = (SettingsSubView) settingsPage.CurrentPage!;
                        await ExpandAllAndAuditBoundsAsync(window, subView, $"Application ({theme.Key}-{width})");

                        // 1) CultureName (LanguageSettingsValue: "" system default + explicit cultures + live AppLocalization switching)
                        var langEntry = (ISingleValueSettingsEntry<string>) appGroup.Single(static e => e.Token == nameof(ApplicationSettingsGroup.CultureName));
                        var langCombo = subView.GetVisualDescendants().OfType<LanguageSettingsValue>().Single();
                        Assert.AreEqual(langEntry.Header, AutomationProperties.GetName(langCombo));
                        var languages = langCombo.ItemsSource!.Cast<CultureInfo>().ToArray();
                        Assert.IsTrue(languages.Any(static c => c.Name is ""));
                        Assert.IsTrue(languages.Any(static c => c.Name is "en-US"));
                        Assert.IsTrue(languages.Any(static c => c.Name is "zh-Hans"));
                        Assert.IsTrue(languages.Any(static c => c.Name is "fr-FR"));

                        var initialLangHeader = langEntry.Header;
                        langCombo.SelectedValue = "en-US";
                        await RenderAsync(window);
                        Assert.AreEqual("en-US", vm.AppSettings.ApplicationSettings.CultureName);
                        Assert.AreEqual("en-US", ((CultureInfo) langCombo.SelectedItem!).Name);
                        Assert.AreEqual("en-US", Strings.CurrentLocale);
                        Assert.AreEqual("en-US", AppLocalization.Instance.CurrentCulture.Name);
                        Assert.AreEqual("en-US", CultureInfo.CurrentUICulture.Name);
                        Assert.AreEqual(Strings.AppSettingsAppLanguageEntryHeader(), langEntry.Header);
                        Assert.AreNotEqual(initialLangHeader, langEntry.Header);
                        Assert.AreEqual(langEntry.Header, AutomationProperties.GetName(langCombo));

                        langCombo.SelectedValue = "";
                        await RenderAsync(window);
                        Assert.AreEqual("", vm.AppSettings.ApplicationSettings.CultureName);
                        Assert.AreSame(AppLocalization.Instance.AvailableLanguages[0], langCombo.SelectedItem);
                        Assert.AreEqual("", ((CultureInfo) langCombo.SelectedItem!).Name);
                        Assert.AreEqual(AppLocalization.Instance.ResolveLanguage(""), Strings.CurrentLocale);

                        langCombo.SelectedValue = "fr-FR";
                        await RenderAsync(window);
                        Assert.AreEqual("fr-FR", vm.AppSettings.ApplicationSettings.CultureName);
                        Assert.AreEqual("fr-FR", ((CultureInfo) langCombo.SelectedItem!).Name);
                        Assert.AreEqual(AppLocalization.Instance.ResolveLanguage("fr-FR"), Strings.CurrentLocale);

                        // 2) Theme (immediate Application.Current.RequestedThemeVariant + inherited window update)
                        var themeCombo = FindEnumComboBox(subView, nameof(ApplicationSettingsGroup.Theme));
                        var inheritedWindow = new Window { Width = 240, Height = 160, Content = new Border() };
                        try
                        {
                            inheritedWindow.Show();
                            SelectEnum(themeCombo, ApplicationTheme.Light);
                            await RenderAsync(window);
                            Assert.AreEqual(ThemeVariant.Light, Application.Current.RequestedThemeVariant);
                            Assert.AreEqual(ThemeVariant.Light, inheritedWindow.ActualThemeVariant);

                            SelectEnum(themeCombo, ApplicationTheme.Dark);
                            await RenderAsync(window);
                            Assert.AreEqual(ThemeVariant.Dark, Application.Current.RequestedThemeVariant);
                            Assert.AreEqual(ThemeVariant.Dark, inheritedWindow.ActualThemeVariant);

                            SelectEnum(themeCombo, ApplicationTheme.Default);
                            await RenderAsync(window);
                            Assert.AreEqual(ThemeVariant.Default, Application.Current.RequestedThemeVariant);

                            SelectEnum(themeCombo, ApplicationTheme.Dark);
                            await RenderAsync(window);
                            Assert.AreEqual(ApplicationTheme.Dark, vm.AppSettings.ApplicationSettings.Theme);
                        }
                        finally
                        {
                            inheritedWindow.Close();
                            Application.Current.RequestedThemeVariant = theme;
                        }

                        // 3) AppFontFamily (FontSettingsValue combo + TokenizingBox + ApplyAppFontFamily)
                        var fontEntry = (ISingleValueSettingsEntry<ObservableCollection<string>>) appGroup.Single(static e => e.Token == nameof(ApplicationSettingsGroup.AppFontFamily));
                        var fontEditor = subView.GetVisualDescendants().OfType<FontSettingsValue>().Single();
                        var fontPanel = fontEditor.FindControl<DockPanel>("FontPanel")!;
                        var fontCombo = fontEditor.FindControl<ComboBox>("FontComboBox")!;
                        var fontTokens = fontEditor.FindControl<TokenizingBox>("FontTokenizingBox")!;
                        Assert.AreEqual(width <= 476, fontPanel.Classes.Contains("narrow"));
                        Assert.AreEqual(fontEntry.Header, AutomationProperties.GetName(fontCombo));
                        Assert.AreEqual(fontEntry.Header, AutomationProperties.GetName(fontTokens));
                        Assert.AreSame(FontSettingsValue.AvailableFonts, fontCombo.ItemsSource);

                        fontTokens.ClearTokens();
                        await RenderAsync(window);

                        if (FontSettingsValue.AvailableFonts.Count > 0)
                        {
                            var pickedFont = FontSettingsValue.AvailableFonts[0];
                            fontCombo.SelectedItem = pickedFont;
                            await RenderAsync(window);
                            Assert.IsTrue(vm.AppSettings.ApplicationSettings.AppFontFamily.Contains(pickedFont.Name));
                        }

                        fontTokens.BringIntoView();
                        await RenderAsync(window);
                        var fontInput = FocusTokenizingInput(fontTokens);
                        window.KeyTextInput("fonts:PixevalCjk#Noto Sans SC");
                        await RenderAsync(window);
                        Press(window, Key.Enter, PhysicalKey.Enter);
                        await RenderAsync(window);
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.AppFontFamily.Contains("fonts:PixevalCjk#Noto Sans SC"));

                        var countBeforeDup = vm.AppSettings.ApplicationSettings.AppFontFamily.Count;
                        Assert.IsTrue(fontInput.Focus());
                        window.KeyTextInput("fonts:PixevalCjk#Noto Sans SC");
                        await RenderAsync(window);
                        Press(window, Key.Enter, PhysicalKey.Enter);
                        await RenderAsync(window);
                        Assert.AreEqual(countBeforeDup, vm.AppSettings.ApplicationSettings.AppFontFamily.Count, "Duplicate font token must be ignored.");

                        Assert.IsTrue(fontInput.Focus());
                        window.KeyTextInput("Anita  Semi-squre, Segoe UI");
                        await RenderAsync(window);
                        Press(window, Key.Enter, PhysicalKey.Enter);
                        await RenderAsync(window);
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.AppFontFamily.Contains("Anita  Semi-squre"));
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.AppFontFamily.Contains("Segoe UI"));
                        AssertWithinWindow(window, fontEditor, $"FontSettingsValue with tokens ({theme.Key}-{width})");
                        AssertWithinWindow(window, fontCombo, $"FontComboBox ({theme.Key}-{width})");
                        AssertWithinWindow(window, fontTokens, $"FontTokenizingBox ({theme.Key}-{width})");

                        var removeBtn = fontTokens.GetVisualDescendants().OfType<Button>()
                            .Last(static b => b.Classes.Contains("tokenizing-token-remove"));
                        await BringControlIntoViewAsync(window, removeBtn);
                        Click(window, removeBtn);
                        await RenderAsync(window);
                        Assert.IsFalse(vm.AppSettings.ApplicationSettings.AppFontFamily.Contains("Segoe UI"));

                        App.ApplyAppFontFamily(["Anita  Semi-squre", "fonts:PixevalCjk#Noto Sans SC"]);
                        var expectedFont = FontFamilyHelper.Create(["Anita  Semi-squre", "fonts:PixevalCjk#Noto Sans SC"]);
                        Assert.AreEqual(expectedFont, Application.Current.Resources["ContentControlThemeFontFamily"]);
                        Assert.AreEqual(expectedFont, Application.Current.Resources[MaterialTokens.Ref.Typeface.Brand]);
                        Assert.AreEqual(expectedFont, Application.Current.Resources[MaterialTokens.Ref.Typeface.Plain]);
                        Assert.AreEqual(originalMonospace, Application.Current.Resources["PixevalMonospaceFontFamily"]);

                        // 4) FileCache (LimitFileCacheSize + FileCacheSizeLimitInMegabytes 1..0x100000 step 128)
                        var fileCacheExpander = FindExpander(subView, nameof(ApplicationSettingsGroup.FileCache));
                        var limitSwitch = fileCacheExpander.GetVisualDescendants().OfType<ToggleSwitch>()
                            .Single(static t => t.DataContext is ISettingsEntry { Token: nameof(FileCacheSettings.LimitFileCacheSize) });
                        var cacheSizeUpDown = FindNumericUpDown(fileCacheExpander, nameof(FileCacheSettings.FileCacheSizeLimitInMegabytes));
                        Assert.AreEqual(1m, cacheSizeUpDown.Minimum);
                        Assert.AreEqual((decimal) 0x100000, cacheSizeUpDown.Maximum);
                        Assert.AreEqual(128m, cacheSizeUpDown.Increment);
                        if (!vm.AppSettings.ApplicationSettings.FileCache.LimitFileCacheSize)
                        {
                            Assert.IsFalse(cacheSizeUpDown.IsEffectivelyEnabled);
                            await ToggleAsync(window, limitSwitch);
                        }
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.FileCache.LimitFileCacheSize);
                        Assert.IsTrue(cacheSizeUpDown.IsEffectivelyEnabled);

                        await SetNumericTextAsync(window, cacheSizeUpDown, "4096");
                        Assert.AreEqual(4096, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual(4224, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);

                        await SetNumericTextAsync(window, cacheSizeUpDown, "0");
                        Assert.AreEqual(4224, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        await SetNumericTextAsync(window, cacheSizeUpDown, "2000000");
                        Assert.AreEqual(4224, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        await SetNumericTextAsync(window, cacheSizeUpDown, "1");
                        Press(window, Key.Down, PhysicalKey.ArrowDown);
                        await RenderAsync(window);
                        Assert.AreEqual(1, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        await SetNumericTextAsync(window, cacheSizeUpDown, ((int) cacheSizeUpDown.Maximum).ToString());
                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual(0x100000, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        await SetNumericTextAsync(window, cacheSizeUpDown, "5120");
                        Assert.AreEqual(5120, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);

                        // 5) HomePage (rows/columns 1..12, toolbar/title toggles)
                        var homeExpander = FindExpander(subView, nameof(ApplicationSettingsGroup.HomePage));
                        var rowsUpDown = FindNumericUpDown(homeExpander, nameof(HomePageSettings.HomePageRows));
                        var colsUpDown = FindNumericUpDown(homeExpander, nameof(HomePageSettings.HomePageColumns));
                        Assert.AreEqual(1m, rowsUpDown.Minimum);
                        Assert.AreEqual(12m, rowsUpDown.Maximum);
                        Assert.AreEqual(1m, rowsUpDown.Increment);
                        Assert.AreEqual(1m, colsUpDown.Minimum);
                        Assert.AreEqual(12m, colsUpDown.Maximum);
                        Assert.AreEqual(1m, colsUpDown.Increment);

                        await SetNumericTextAsync(window, rowsUpDown, "9");
                        await SetNumericTextAsync(window, colsUpDown, "4");
                        Assert.AreEqual(9, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                        Assert.AreEqual(4, vm.AppSettings.ApplicationSettings.HomePage.HomePageColumns);

                        var toolbarToggle = FindToggleSwitch(homeExpander, nameof(HomePageSettings.HideHomePageToolbar));
                        var titleToggle = FindToggleSwitch(homeExpander, nameof(HomePageSettings.HideHomePageCardTitle));
                        await ToggleAsync(window, toolbarToggle);
                        await ToggleAsync(window, titleToggle);
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.HomePage.HideHomePageToolbar);
                        Assert.IsTrue(vm.AppSettings.ApplicationSettings.HomePage.HideHomePageCardTitle);

                        // 6) YAML / JSON Save / Reload round-trip
                        AppInfo.SaveAppSettings(vm.AppSettings);
                        var reloaded = AppInfo.LoadAppSettings(logger)!;
                        Assert.AreEqual("fr-FR", reloaded.ApplicationSettings.CultureName);
                        Assert.AreEqual(ApplicationTheme.Dark, reloaded.ApplicationSettings.Theme);
                        CollectionAssert.AreEqual(
                            vm.AppSettings.ApplicationSettings.AppFontFamily.ToArray(),
                            reloaded.ApplicationSettings.AppFontFamily.ToArray());
                        Assert.IsTrue(reloaded.ApplicationSettings.FileCache.LimitFileCacheSize);
                        Assert.AreEqual(5120, reloaded.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                        Assert.AreEqual(9, reloaded.ApplicationSettings.HomePage.HomePageRows);
                        Assert.AreEqual(4, reloaded.ApplicationSettings.HomePage.HomePageColumns);
                        Assert.IsTrue(reloaded.ApplicationSettings.HomePage.HideHomePageToolbar);
                        Assert.IsTrue(reloaded.ApplicationSettings.HomePage.HideHomePageCardTitle);
                    }
                    finally
                    {
                        window.Close();
                        App.AppViewModel.AppSettings.ApplicationSettings = new() { CultureName = "zh-Hans" };
                        AppLocalization.Instance.SetLanguage("zh-Hans");
                        App.ApplyAppFontFamily([]);
                    }
                }
            }
        });

    [TestMethod]
    public Task BrowsingExperienceSettingsGroupCoversEditorsTokensAndBounds() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var logger = App.Services!.GetRequiredService<FileLogger>();

            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
            {
                foreach (var width in new[] { 360d, 1000d })
                {
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window
                    {
                        Width = width,
                        Height = 800,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);

                        var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        var browsingGroup = vm.LocalGroups[2];
                        Assert.AreEqual(10, browsingGroup.Count);
                        await OpenGroupAsync(window, settingsPage, mainView, browsingGroup);
                        var subView = (SettingsSubView) settingsPage.CurrentPage!;
                        await ExpandAllAndAuditBoundsAsync(window, subView, $"Browsing ({theme.Key}-{width})");

                        // 1) ThumbnailLayout (ThumbnailLayoutType + 4 item sizes 50..1000 step 10)
                        var layoutExpander = FindExpander(subView, nameof(BrowsingExperienceSettingsGroup.ThumbnailLayout));
                        var layoutTypeCombo = layoutExpander.GetVisualDescendants().OfType<EnumComboBox>()
                            .Single(static c => c.DataContext is ISettingsEntry { Token: nameof(ThumbnailLayoutSettings.ThumbnailLayoutType) });
                        SelectEnum(layoutTypeCombo, ThumbnailLayoutType.Masonry);
                        await RenderAsync(window);
                        Assert.AreEqual(ThumbnailLayoutType.Masonry, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.ThumbnailLayoutType);
                        SelectEnum(layoutTypeCombo, ThumbnailLayoutType.Grid);
                        await RenderAsync(window);
                        Assert.AreEqual(ThumbnailLayoutType.Grid, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.ThumbnailLayoutType);

                        foreach (var (token, targetValue) in new[]
                        {
                            (nameof(ThumbnailLayoutSettings.IllustrationLinedFlowItemHeight), 260),
                            (nameof(ThumbnailLayoutSettings.IllustrationGridItemSize), 180),
                            (nameof(ThumbnailLayoutSettings.IllustrationGridLineSize), 240),
                            (nameof(ThumbnailLayoutSettings.IllustrationMasonryColumnWidth), 320)
                        })
                        {
                            var upDown = FindNumericUpDown(layoutExpander, token);
                            Assert.AreEqual(50m, upDown.Minimum);
                            Assert.AreEqual(1000m, upDown.Maximum);
                            Assert.AreEqual(10m, upDown.Increment);
                            await SetNumericTextAsync(window, upDown, targetValue.ToString());
                        }
                        var layoutSettings = vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout;
                        Assert.AreEqual(260, layoutSettings.IllustrationLinedFlowItemHeight);
                        Assert.AreEqual(180, layoutSettings.IllustrationGridItemSize);
                        Assert.AreEqual(240, layoutSettings.IllustrationGridLineSize);
                        Assert.AreEqual(320, layoutSettings.IllustrationMasonryColumnWidth);

                        // 2) BrowseMode & BrowseDirection
                        var browseModeCombo = FindEnumComboBox(subView, nameof(BrowsingExperienceSettingsGroup.BrowseMode));
                        SelectEnum(browseModeCombo, BrowseMode.Continuous);
                        await RenderAsync(window);
                        Assert.AreEqual(BrowseMode.Continuous, vm.AppSettings.BrowsingExperienceSettings.BrowseMode);

                        var browseDirCombo = FindEnumComboBox(subView, nameof(BrowsingExperienceSettingsGroup.BrowseDirection));
                        SelectEnum(browseDirCombo, Orientation.Vertical);
                        await RenderAsync(window);
                        Assert.AreEqual(Orientation.Vertical, vm.AppSettings.BrowsingExperienceSettings.BrowseDirection);

                        // 3) AutoPlay (1..60, mode, scope)
                        var autoPlayExpander = FindExpander(subView, nameof(BrowsingExperienceSettingsGroup.AutoPlay));
                        var intervalUpDown = FindNumericUpDown(autoPlayExpander, nameof(AutoPlaySettings.IllustrationViewerAutoPlayInterval));
                        Assert.AreEqual(1m, intervalUpDown.Minimum);
                        Assert.AreEqual(60m, intervalUpDown.Maximum);
                        Assert.AreEqual(1m, intervalUpDown.Increment);
                        await SetNumericTextAsync(window, intervalUpDown, "15");
                        Assert.AreEqual(15, vm.AppSettings.BrowsingExperienceSettings.AutoPlay.IllustrationViewerAutoPlayInterval);

                        var autoPlayModeCombo = FindEnumComboBox(autoPlayExpander, nameof(AutoPlaySettings.IllustrationViewerAutoPlayMode));
                        SelectEnum(autoPlayModeCombo, IllustrationViewerAutoPlayMode.Loop);
                        await RenderAsync(window);
                        Assert.AreEqual(IllustrationViewerAutoPlayMode.Loop, vm.AppSettings.BrowsingExperienceSettings.AutoPlay.IllustrationViewerAutoPlayMode);

                        var autoPlayScopeCombo = FindEnumComboBox(autoPlayExpander, nameof(AutoPlaySettings.IllustrationViewerAutoPlayScope));
                        SelectEnum(autoPlayScopeCombo, IllustrationViewerAutoPlayScope.AllWorks);
                        await RenderAsync(window);
                        Assert.AreEqual(IllustrationViewerAutoPlayScope.AllWorks, vm.AppSettings.BrowsingExperienceSettings.AutoPlay.IllustrationViewerAutoPlayScope);

                        // 4) TargetFilter
                        var targetFilterCombo = FindEnumComboBox(subView, nameof(BrowsingExperienceSettingsGroup.TargetFilter));
                        SelectEnum(targetFilterCombo, TargetFilter.ForIos);
                        await RenderAsync(window);
                        Assert.AreEqual(TargetFilter.ForIos, vm.AppSettings.BrowsingExperienceSettings.TargetFilter);

                        // 5) BlockedTags & PinnedTags (TokenizingBox add / dedup / remove)
                        await VerifyTagCollectionEditorAsync(
                            window,
                            subView,
                            nameof(BrowsingExperienceSettingsGroup.BlockedTags),
                            vm.AppSettings.BrowsingExperienceSettings.BlockedTags,
                            "blocked-alpha 中文",
                            "blocked-beta");
                        await VerifyTagCollectionEditorAsync(
                            window,
                            subView,
                            nameof(BrowsingExperienceSettingsGroup.PinnedTags),
                            vm.AppSettings.BrowsingExperienceSettings.PinnedTags,
                            "pinned-alpha 中文",
                            "pinned-beta");

                        // 6) OpenWorkInfoByDefault & OpenUserInfoByDefault
                        var openWorkToggle = FindToggleSwitch(subView, nameof(BrowsingExperienceSettingsGroup.OpenWorkInfoByDefault));
                        var openUserToggle = FindToggleSwitch(subView, nameof(BrowsingExperienceSettingsGroup.OpenUserInfoByDefault));
                        await ToggleAsync(window, openWorkToggle);
                        await ToggleAsync(window, openUserToggle);
                        Assert.IsTrue(vm.AppSettings.BrowsingExperienceSettings.OpenWorkInfoByDefault);
                        Assert.IsFalse(vm.AppSettings.BrowsingExperienceSettings.OpenUserInfoByDefault);

                        // 7) YAML Save / Reload round-trip
                        AppInfo.SaveAppSettings(vm.AppSettings);
                        var reloaded = AppInfo.LoadAppSettings(logger)!.BrowsingExperienceSettings;
                        Assert.AreEqual(ThumbnailLayoutType.Grid, reloaded.ThumbnailLayout.ThumbnailLayoutType);
                        Assert.AreEqual(260, reloaded.ThumbnailLayout.IllustrationLinedFlowItemHeight);
                        Assert.AreEqual(180, reloaded.ThumbnailLayout.IllustrationGridItemSize);
                        Assert.AreEqual(240, reloaded.ThumbnailLayout.IllustrationGridLineSize);
                        Assert.AreEqual(320, reloaded.ThumbnailLayout.IllustrationMasonryColumnWidth);
                        Assert.AreEqual(BrowseMode.Continuous, reloaded.BrowseMode);
                        Assert.AreEqual(Orientation.Vertical, reloaded.BrowseDirection);
                        Assert.AreEqual(15, reloaded.AutoPlay.IllustrationViewerAutoPlayInterval);
                        Assert.AreEqual(IllustrationViewerAutoPlayMode.Loop, reloaded.AutoPlay.IllustrationViewerAutoPlayMode);
                        Assert.AreEqual(IllustrationViewerAutoPlayScope.AllWorks, reloaded.AutoPlay.IllustrationViewerAutoPlayScope);
                        Assert.AreEqual(TargetFilter.ForIos, reloaded.TargetFilter);
                        CollectionAssert.AreEqual(new[] { "blocked-alpha 中文" }, reloaded.BlockedTags);
                        CollectionAssert.AreEqual(new[] { "pinned-alpha 中文" }, reloaded.PinnedTags);
                        Assert.IsTrue(reloaded.OpenWorkInfoByDefault);
                        Assert.IsFalse(reloaded.OpenUserInfoByDefault);
                    }
                    finally
                    {
                        window.Close();
                        App.AppViewModel.AppSettings.BrowsingExperienceSettings = new();
                    }
                }
            }
        });

    [TestMethod]
    public Task BlockedUsersSettingsExpanderCoversValidationCrudContrastNarrowLayoutCancelAndAccountIsolation() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var client = App.Services!.GetRequiredService<MakoClient>();
            var session = App.Services!.GetRequiredService<IUserSessionService>();
            var storage = App.Services!.GetRequiredService<StorageEngine>();
            using var fixture = new OfflineSearchFixture(client);
            var activeAccountId = 900001L;
            fixture.AuthResponseFactory = (_, _) => Task.FromResult(CreateAuthJson(activeAccountId));
            client.SetRefreshToken("fixture-blocked-users-1");
            await FixtureAuthentication.IdentifyAsync(client);
            Assert.AreEqual(900001L, session.CurrentUserId);

            var pendingRequests = Channel.CreateUnbounded<PendingUserRequest>();
            var pendingList = new List<PendingUserRequest>();
            Func<long, string>? autoNameFactory = null;
            var blockNext = 0;
            var failNext = false;

            fixture.UserResponseFactory = async (request, token) =>
            {
                if (request.RequestUri?.AbsolutePath is not "/v2/user/detail")
                    throw new InvalidOperationException($"Unexpected user path: {request.RequestUri?.AbsolutePath}");

                var userId = long.Parse(HttpUtility.ParseQueryString(request.RequestUri.Query)["user_id"]!);
                if (Interlocked.Exchange(ref blockNext, 0) is 1)
                {
                    var pending = new PendingUserRequest(userId, token);
                    pendingList.Add(pending);
                    await pendingRequests.Writer.WriteAsync(pending, CancellationToken.None);
                    // Intentionally complete even if canceled so late-response isolation is exercised.
                    return await pending.Response.Task;
                }

                if (failNext)
                {
                    failNext = false;
                    throw new HttpRequestException("Offline blocked-user network failure");
                }

                return CreateUserDetailJson(userId, autoNameFactory?.Invoke(userId) ?? LongBlockedUserName);
            };

            try
            {
                // Part A: Light/Dark x 360/1000 validation, CRUD, narrow layout & OnSurfaceVariant contrast
                foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    foreach (var width in new[] { 360d, 1000d })
                    {
                        var settingsPage = UiTestSession.Create<SettingsPage>();
                        var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                        var host = new PageTestHost { Content = settingsPage };
                        var window = new Window
                        {
                            Width = width,
                            Height = 800,
                            RequestedThemeVariant = theme,
                            Content = host.Shell
                        };
                        try
                        {
                            window.Show();
                            await RenderAsync(window);
                            var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                            var browsingGroup = vm.LocalGroups[2];
                            await OpenGroupAsync(window, settingsPage, mainView, browsingGroup);
                            var subView = (SettingsSubView) settingsPage.CurrentPage!;

                            var expander = subView.GetVisualDescendants().OfType<BlockedUsersSettingsExpander>().Single();
                            expander.IsExpanded = true;
                            await RenderAsync(window);

                            var targetBox = expander.FindControl<TextBox>("TargetIdTextBox")!;
                            var addButton = expander.FindControl<IconButton>("AddUserButton")!;
                            var refreshAllButton = expander.FindControl<IconButton>("RefreshAllButton")!;
                            var errorBar = expander.FindControl<InfoBar>("ErrorTextBlock")!;
                            Assert.AreEqual(
                                Strings.BlockedUsersSettingsExpanderTargetIdTextBoxPlaceholderText(),
                                AutomationProperties.GetName(targetBox));
                            Assert.IsFalse(string.IsNullOrWhiteSpace(AutomationProperties.GetName(addButton)));
                            Assert.IsFalse(string.IsNullOrWhiteSpace(AutomationProperties.GetName(refreshAllButton)));

                            await BringControlIntoViewAsync(window, targetBox);
                            await BringControlIntoViewAsync(window, addButton);
                            AssertWithinWindow(window, targetBox, $"BlockedUsers TargetIdTextBox ({theme.Key}-{width})");
                            AssertWithinWindow(window, addButton, $"BlockedUsers AddUserButton ({theme.Key}-{width})");

                            // 1) Invalid / zero / negative IDs show localized error without HTTP request
                            foreach (var invalid in new[] { "", "   ", "0", "-1", "-99", "abc", "9223372036854775808" })
                            {
                                var requestsBefore = fixture.RequestLog.Count;
                                targetBox.Text = invalid;
                                await BringControlIntoViewAsync(window, addButton);
                                Click(window, addButton);
                                await RenderAsync(window);
                                Assert.IsTrue(errorBar.IsVisible, $"Invalid ID '{invalid}' must show error.");
                                Assert.AreEqual(Strings.BlockedUsersSettingsExpanderInvalidUserId(), errorBar.Text);
                                Assert.AreEqual(requestsBefore, fixture.RequestLog.Count, $"Invalid ID '{invalid}' must not call HTTP.");
                                Assert.AreEqual(0L, storage.CountBlockedUsers());
                            }

                            // 2) Valid ID fetches via offline HTTP, upserts DB, clears input, renders row within 360 DIP
                            autoNameFactory = static id => id is 700101 ? LongBlockedUserName : $"User {id}";
                            targetBox.Text = "700101";
                            await BringControlIntoViewAsync(window, addButton);
                            Click(window, addButton);
                            await UntilAsync(() => expander.Users.Count is 1 && addButton.IsEnabled);
                            await RenderAsync(window);

                            Assert.IsFalse(errorBar.IsVisible);
                            Assert.AreEqual("", targetBox.Text);
                            Assert.IsTrue(storage.IsUserBlocked(700101));
                            Assert.AreEqual(LongBlockedUserName, FindBlockedUser(storage, 700101)?.UserName);

                            // Verify row bounds and OnSurfaceVariant contrast >= 4.5
                            var rowGrid = expander.GetVisualDescendants().OfType<Grid>()
                                .Single(static g => g.DataContext is BlockedUserRecord { Id: 700101 });
                            await BringControlIntoViewAsync(window, rowGrid);
                            var presenter = rowGrid.GetVisualDescendants().OfType<UserBasicInfoPresenter>().Single();
                            var idBlock = rowGrid.GetVisualDescendants().OfType<TextBlock>()
                                .Single(static t => t.Text is "700101");
                            var refreshBtn = rowGrid.GetVisualDescendants().OfType<IconButton>()
                                .Single(static b => b.Name is "RefreshUserButton");
                            var deleteBtn = rowGrid.GetVisualDescendants().OfType<IconButton>()
                                .Single(static b => b.Name is "DeleteUserButton");
                            var itemCard = rowGrid.GetVisualAncestors().OfType<SettingsCard>().First();

                            AssertWithinWindow(window, presenter, $"BlockedUser presenter ({theme.Key}-{width})");
                            AssertWithinWindow(window, idBlock, $"BlockedUser idBlock ({theme.Key}-{width})");
                            AssertWithinWindow(window, refreshBtn, $"BlockedUser refreshBtn ({theme.Key}-{width})");
                            AssertWithinWindow(window, deleteBtn, $"BlockedUser deleteBtn ({theme.Key}-{width})");

                            var idColor = GetBrushColor(idBlock.Foreground);
                            Assert.IsTrue(idBlock.TryFindResource(MaterialTokens.Sys.Color.OnSurfaceVariant, theme, out var onSurfaceVariant));
                            Assert.AreEqual((Color) onSurfaceVariant!, idColor);
                            Assert.IsTrue(Contrast(idBlock.Foreground, itemCard.Background) >= 4.5,
                                $"Id OnSurfaceVariant contrast must be >= 4.5 in {theme.Key}.");

                            // 3) Add second user, then single refresh & refresh-all
                            targetBox.Text = "700102";
                            await BringControlIntoViewAsync(window, addButton);
                            Click(window, addButton);
                            await UntilAsync(() => expander.Users.Count is 2 && addButton.IsEnabled);
                            await RenderAsync(window);

                            autoNameFactory = static id => id is 700101 ? "Refreshed Single 700101" : "Unchanged 700102";
                            var row700101Refresh = expander.GetVisualDescendants().OfType<IconButton>()
                                .Single(static b => b.Name is "RefreshUserButton" && b.Tag is BlockedUserRecord { Id: 700101 });
                            await BringControlIntoViewAsync(window, row700101Refresh);
                            Click(window, row700101Refresh);
                            await UntilAsync(() => expander.Users.Single(static u => u.Id is 700101).UserName is "Refreshed Single 700101" && addButton.IsEnabled);
                            Assert.AreEqual("Refreshed Single 700101", FindBlockedUser(storage, 700101)?.UserName);
                            Assert.AreEqual("User 700102", expander.Users.Single(static u => u.Id is 700102).UserName);

                            autoNameFactory = static id => $"RefreshAll {id}";
                            await BringControlIntoViewAsync(window, refreshAllButton);
                            Click(window, refreshAllButton);
                            await UntilAsync(() =>
                                expander.Users.Single(static u => u.Id is 700101).UserName is "RefreshAll 700101"
                                && expander.Users.Single(static u => u.Id is 700102).UserName is "RefreshAll 700102"
                                && addButton.IsEnabled);
                            Assert.AreEqual("RefreshAll 700101", FindBlockedUser(storage, 700101)?.UserName);
                            Assert.AreEqual("RefreshAll 700102", FindBlockedUser(storage, 700102)?.UserName);

                            // 4) Network failure shows error banner and preserves input
                            failNext = true;
                            targetBox.Text = "700103";
                            await BringControlIntoViewAsync(window, addButton);
                            Click(window, addButton);
                            await UntilAsync(() => errorBar.IsVisible && addButton.IsEnabled);
                            Assert.AreEqual("700103", targetBox.Text);
                            Assert.IsFalse(storage.IsUserBlocked(700103));

                            // 5) Delete removes DB record and UI row
                            foreach (var id in new[] { 700101L, 700102L })
                            {
                                var deleteButton = expander.GetVisualDescendants().OfType<IconButton>()
                                    .Single(b => b.Name is "DeleteUserButton" && b.Tag is BlockedUserRecord item && item.Id == id);
                                await BringControlIntoViewAsync(window, deleteButton);
                                Click(window, deleteButton);
                                await UntilAsync(() => !expander.IsBusy && !storage.IsUserBlocked(id) && expander.Users.All(u => u.Id != id));
                                await RenderAsync(window);
                            }
                            Assert.AreEqual(0L, storage.CountBlockedUsers());
                        }
                        finally
                        {
                            window.Close();
                            foreach (var id in GetBlockedUserIds(storage))
                                _ = storage.TryDeleteBlockedUser(id);
                        }
                    }
                }

                // Part B: Re-entrancy guard, OnUnloaded cancellation (Add & Refresh), and cross-account isolation
                {
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);
                        var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        await OpenGroupAsync(window, settingsPage, mainView, vm.LocalGroups[2]);
                        var subView = (SettingsSubView) settingsPage.CurrentPage!;
                        var expander = subView.GetVisualDescendants().OfType<BlockedUsersSettingsExpander>().Single();
                        expander.IsExpanded = true;
                        await RenderAsync(window);

                        var targetBox = expander.FindControl<TextBox>("TargetIdTextBox")!;
                        var addButton = expander.FindControl<IconButton>("AddUserButton")!;
                        var refreshAllButton = expander.FindControl<IconButton>("RefreshAllButton")!;
                        var errorBar = expander.FindControl<InfoBar>("ErrorTextBlock")!;

                        // Seed 700201 first so row refresh & delete buttons exist during re-entrancy test.
                        autoNameFactory = static id => $"Seed {id}";
                        targetBox.Text = "700201";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        await UntilAsync(() => expander.Users.Count is 1 && addButton.IsEnabled);

                        var rowRefreshBtn = expander.GetVisualDescendants().OfType<IconButton>()
                            .Single(static b => b.Name is "RefreshUserButton");
                        var rowDeleteBtn = expander.GetVisualDescendants().OfType<IconButton>()
                            .Single(static b => b.Name is "DeleteUserButton");

                        // 1) Re-entrancy blocked while Add is pending
                        blockNext = 1;
                        targetBox.Text = "700202";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        var pendingAdd = await NextPendingAsync(pendingRequests);
                        await RenderAsync(window);

                        Assert.IsTrue(expander.IsBusy);
                        Assert.IsFalse(addButton.IsEnabled);
                        Assert.IsFalse(refreshAllButton.IsEnabled);
                        Assert.IsFalse(rowRefreshBtn.IsEnabled);
                        Assert.IsFalse(rowDeleteBtn.IsEnabled);

                        var requestsWhileBusy = fixture.RequestLog.Count;
                        addButton.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, addButton));
                        refreshAllButton.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, refreshAllButton));
                        rowRefreshBtn.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, rowRefreshBtn));
                        rowDeleteBtn.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, rowDeleteBtn));
                        await RenderAsync(window);

                        Assert.AreEqual(requestsWhileBusy, fixture.RequestLog.Count, "Concurrent clicks while busy must not issue requests.");
                        Assert.IsTrue(storage.IsUserBlocked(700201), "Concurrent delete click while busy must be blocked.");

                        pendingAdd.Response.SetResult(CreateUserDetailJson(700202, "Added 700202"));
                        await UntilAsync(() => !expander.IsBusy && expander.Users.Count is 2);
                        Assert.IsTrue(addButton.IsEnabled);
                        Assert.AreEqual("", targetBox.Text);

                        // 2) OnUnloaded / page close cancels in-flight Add without showing error banner
                        blockNext = 1;
                        targetBox.Text = "700203";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        var canceledAdd = await NextPendingAsync(pendingRequests);
                        Assert.IsFalse(canceledAdd.Token.IsCancellationRequested);

                        host.Shell.ClosePage(settingsPage);
                        await RenderAsync(window);
                        await UntilAsync(() => canceledAdd.Token.IsCancellationRequested);
                        Assert.IsTrue(canceledAdd.Token.IsCancellationRequested, "Closing page must cancel Add token.");
                        canceledAdd.Response.SetResult(CreateUserDetailJson(700203, "Late Add 700203"));
                        await RenderAsync(window);
                        Assert.IsFalse(storage.IsUserBlocked(700203), "Late Add response after close must not write DB.");
                        Assert.AreEqual("700203", targetBox.Text, "Late Add response after close must not clear input.");
                        Assert.IsFalse(errorBar.IsVisible, "Canceled Add must not display an error banner.");

                        // 3) Re-open SettingsPage and verify OnUnloaded cancels in-flight Refresh without error banner
                        settingsPage = UiTestSession.Create<SettingsPage>();
                        vm = (SettingsPageViewModel) settingsPage.DataContext!;
                        host.Shell.NavigateTo(settingsPage);
                        await RenderAsync(window);
                        mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        await OpenGroupAsync(window, settingsPage, mainView, vm.LocalGroups[2]);
                        subView = (SettingsSubView) settingsPage.CurrentPage!;
                        expander = subView.GetVisualDescendants().OfType<BlockedUsersSettingsExpander>().Single();
                        expander.IsExpanded = true;
                        await UntilAsync(() => expander.Users.Count is 2);
                        await RenderAsync(window);

                        targetBox = expander.FindControl<TextBox>("TargetIdTextBox")!;
                        addButton = expander.FindControl<IconButton>("AddUserButton")!;
                        errorBar = expander.FindControl<InfoBar>("ErrorTextBlock")!;
                        rowRefreshBtn = expander.GetVisualDescendants().OfType<IconButton>()
                            .Single(static b => b.Name is "RefreshUserButton" && b.Tag is BlockedUserRecord { Id: 700201 });

                        blockNext = 1;
                        await BringControlIntoViewAsync(window, rowRefreshBtn);
                        Click(window, rowRefreshBtn);
                        var canceledRefresh = await NextPendingAsync(pendingRequests);
                        Assert.IsFalse(canceledRefresh.Token.IsCancellationRequested);

                        host.Shell.ClosePage(settingsPage);
                        await RenderAsync(window);
                        await UntilAsync(() => canceledRefresh.Token.IsCancellationRequested);
                        Assert.IsTrue(canceledRefresh.Token.IsCancellationRequested, "Closing page must cancel Refresh token.");
                        canceledRefresh.Response.SetCanceled(canceledRefresh.Token);
                        await RenderAsync(window);
                        Assert.AreEqual("Seed 700201", FindBlockedUser(storage, 700201)?.UserName);
                        Assert.IsFalse(errorBar.IsVisible, "Canceled Refresh must not display an error banner.");

                        // 4) Cross-account switch (A -> B and A -> B -> A) isolates late responses while same-account refresh stays valid
                        settingsPage = UiTestSession.Create<SettingsPage>();
                        vm = (SettingsPageViewModel) settingsPage.DataContext!;
                        host.Shell.NavigateTo(settingsPage);
                        await RenderAsync(window);
                        mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        await OpenGroupAsync(window, settingsPage, mainView, vm.LocalGroups[2]);
                        subView = (SettingsSubView) settingsPage.CurrentPage!;
                        expander = subView.GetVisualDescendants().OfType<BlockedUsersSettingsExpander>().Single();
                        expander.IsExpanded = true;
                        await UntilAsync(() => expander.Users.Count is 2);
                        await RenderAsync(window);

                        targetBox = expander.FindControl<TextBox>("TargetIdTextBox")!;
                        addButton = expander.FindControl<IconButton>("AddUserButton")!;
                        errorBar = expander.FindControl<InfoBar>("ErrorTextBlock")!;

                        // Account A (900001) starts Add 700301 -> switch to Account B (900002) -> late response resolves
                        blockNext = 1;
                        targetBox.Text = "700301";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        var accountAPending = await NextPendingAsync(pendingRequests);

                        activeAccountId = 900002L;
                        client.SetRefreshToken("fixture-blocked-users-2");
                        await FixtureAuthentication.IdentifyAsync(client);
                        Assert.AreEqual(900002L, session.CurrentUserId);
                        await UntilAsync(() => !expander.IsBusy && addButton.IsEnabled && accountAPending.Token.IsCancellationRequested);
                        Assert.IsTrue(accountAPending.Token.IsCancellationRequested, "Switching accounts cancels previous account request.");

                        accountAPending.Response.SetResult(CreateUserDetailJson(700301, "Account A Late 700301"));
                        await RenderAsync(window);
                        Assert.IsFalse(storage.IsUserBlocked(700301), "Account A late response must not write DB under Account B.");
                        Assert.AreEqual("700301", targetBox.Text, "Account A late response must not clear Account B input.");
                        Assert.IsFalse(errorBar.IsVisible, "Account A cancellation must not show error under Account B.");

                        // Account B -> switch to A -> switch back to B (A -> B -> A lifetime check on Account B's request)
                        blockNext = 1;
                        targetBox.Text = "700302";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        var accountBPending = await NextPendingAsync(pendingRequests);

                        activeAccountId = 900001L;
                        client.SetRefreshToken("fixture-blocked-users-a-again");
                        await FixtureAuthentication.IdentifyAsync(client);
                        activeAccountId = 900002L;
                        client.SetRefreshToken("fixture-blocked-users-b-again");
                        await FixtureAuthentication.IdentifyAsync(client);
                        await UntilAsync(() => !expander.IsBusy && addButton.IsEnabled);

                        accountBPending.Response.SetException(new HttpRequestException("Late failure from abandoned lifetime"));
                        await RenderAsync(window);
                        Assert.IsFalse(storage.IsUserBlocked(700302));
                        Assert.AreEqual("700302", targetBox.Text);
                        Assert.IsFalse(errorBar.IsVisible, "Abandoned account failure must not display an error banner.");

                        // Same-account token renewal keeps operation valid
                        blockNext = 1;
                        targetBox.Text = "700303";
                        await BringControlIntoViewAsync(window, addButton);
                        Click(window, addButton);
                        var sameAccountPending = await NextPendingAsync(pendingRequests);
                        await FixtureAuthentication.IdentifyAsync(client);
                        await RenderAsync(window);
                        Assert.IsFalse(sameAccountPending.Token.IsCancellationRequested, "Same-account token refresh must not cancel operation.");
                        sameAccountPending.Response.SetResult(CreateUserDetailJson(700303, "Same Account 700303"));
                        await UntilAsync(() => storage.IsUserBlocked(700303) && !expander.IsBusy);
                        Assert.AreEqual("Same Account 700303", FindBlockedUser(storage, 700303)?.UserName);
                        Assert.AreEqual("", targetBox.Text);
                    }
                    finally
                    {
                        foreach (var pending in pendingList)
                            _ = pending.Response.TrySetResult(CreateUserDetailJson(pending.UserId, "Cleanup"));
                        window.Close();
                        foreach (var id in GetBlockedUserIds(storage))
                            _ = storage.TryDeleteBlockedUser(id);
                    }
                }

                Assert.IsEmpty(fixture.UnexpectedRequests);
            }
            finally
            {
                foreach (var pending in pendingList)
                    _ = pending.Response.TrySetResult(CreateUserDetailJson(pending.UserId, "Cleanup"));
            }

            static IReadOnlyList<long> GetBlockedUserIds(StorageEngine engine) =>
                [.. engine.GetAllBlockedUsers().Select(static u => u.Id)];
        });

    [TestMethod]
    public Task SearchSettingsGroupAndNovelSettingsPersistenceCoverAllOptionsAndYaml() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var logger = App.Services!.GetRequiredService<FileLogger>();

            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
            {
                foreach (var width in new[] { 360d, 1000d })
                {
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window
                    {
                        Width = width,
                        Height = 800,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);

                        AssertLocalGroupBaseline(vm);

                        var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                        var searchGroup = vm.LocalGroups[3];
                        Assert.AreEqual(3, searchGroup.Count);
                        await OpenGroupAsync(window, settingsPage, mainView, searchGroup);
                        var subView = (SettingsSubView) settingsPage.CurrentPage!;
                        await ExpandAllAndAuditBoundsAsync(window, subView, $"Search ({theme.Key}-{width})");

                        // 1) SauceNaoApiKey (fixture value only)
                        var apiKeyBox = subView.GetVisualDescendants().OfType<TextBox>()
                            .Single(static t => t.DataContext is ISettingsEntry { Token: nameof(SearchSettingsGroup.SauceNaoApiKey) });
                        apiKeyBox.BringIntoView();
                        await RenderAsync(window);
                        Assert.IsTrue(apiKeyBox.Focus());
                        apiKeyBox.SelectAll();
                        window.KeyTextInput("fixture-saucenao-key");
                        await RenderAsync(window);
                        Assert.AreEqual("fixture-saucenao-key", vm.AppSettings.SearchSettings.SauceNaoApiKey);

                        // 2) DefaultSimpleWorkType & WorkKind mapping
                        var workTypeCombo = FindEnumComboBox(subView, nameof(SearchSettingsGroup.DefaultSimpleWorkType));
                        SelectEnum(workTypeCombo, SimpleWorkKind.Illustration);
                        await RenderAsync(window);
                        Assert.AreEqual(SimpleWorkKind.Illustration, vm.AppSettings.SearchSettings.DefaultSimpleWorkType);
                        Assert.AreEqual(WorkKind.Illustration, vm.AppSettings.SearchSettings.WorkKind);

                        SelectEnum(workTypeCombo, SimpleWorkKind.Novel);
                        await RenderAsync(window);
                        Assert.AreEqual(SimpleWorkKind.Novel, vm.AppSettings.SearchSettings.DefaultSimpleWorkType);
                        Assert.AreEqual(WorkKind.Novel, vm.AppSettings.SearchSettings.WorkKind);

                        // 3) RankOptions (17 illustration items, 12 novel items)
                        var rankExpander = FindExpander(subView, nameof(SearchSettingsGroup.RankOptions));
                        var illustRankCombo = FindEnumComboBox(rankExpander, nameof(RankOptionsSettings.IllustrationRankOption));
                        var novelRankCombo = FindEnumComboBox(rankExpander, nameof(RankOptionsSettings.NovelRankOption));
                        Assert.AreEqual(17, illustRankCombo.ItemsSource!.Cast<object>().Count());
                        Assert.AreEqual(12, novelRankCombo.ItemsSource!.Cast<object>().Count());
                        CollectionAssert.AreEqual(
                            LocalSettingsEntryHelper.RegisteredAttach[SimpleWorkKind.Illustration].ToArray(),
                            illustRankCombo.ItemsSource!.Cast<SymbolComboBoxItem>().ToArray());
                        CollectionAssert.AreEqual(
                            LocalSettingsEntryHelper.RegisteredAttach[SimpleWorkKind.Novel].ToArray(),
                            novelRankCombo.ItemsSource!.Cast<SymbolComboBoxItem>().ToArray());

                        SelectEnum(illustRankCombo, RankMode.DayR18Ai);
                        SelectEnum(novelRankCombo, RankMode.WeekAi);
                        await RenderAsync(window);
                        Assert.AreEqual(RankMode.DayR18Ai, vm.AppSettings.SearchSettings.RankOptions.IllustrationRankOption);
                        Assert.AreEqual(RankMode.WeekAi, vm.AppSettings.SearchSettings.RankOptions.NovelRankOption);

                        // 4) Search & NovelSettingsGroup JsonColorConverter (#AARRGGBB) + LocalValueReset round-trip
                        var novelSettings = vm.AppSettings.NovelSettings;
                        novelSettings.NovelFontColor = 0xFF12AB34;
                        novelSettings.NovelBackground = 0x80FEDCBA;
                        novelSettings.NovelFontWeight = FontWeight.SemiBold;
                        novelSettings.NovelFontFamily = ["Arial", "Consolas"];
                        novelSettings.NovelFontSize = 22;
                        novelSettings.NovelLineHeight = 36;
                        novelSettings.NovelMaxWidth = 850;

                        var serializedJson = JsonSerializer.Serialize(vm.AppSettings, SettingsSerializerContext.Default.AppSettings);
                        StringAssert.Contains(serializedJson, "#FF12AB34");
                        StringAssert.Contains(serializedJson, "#80FEDCBA");

                        var serializedYaml = PixevalConfigMethods.JsonToYaml(serializedJson);
                        StringAssert.Contains(serializedYaml, "#FF12AB34");
                        StringAssert.Contains(serializedYaml, "#80FEDCBA");

                        Assert.ThrowsExactly<FormatException>(() => JsonSerializer.Deserialize(
                            """
                            {
                              "NovelSettings": {
                                "NovelFontColor": "not-a-color"
                              }
                            }
                            """,
                            SettingsSerializerContext.Default.AppSettings));

                        AppInfo.SaveAppSettings(vm.AppSettings);
                        var reloaded = AppInfo.LoadAppSettings(logger)!;
                        Assert.AreEqual("fixture-saucenao-key", reloaded.SearchSettings.SauceNaoApiKey);
                        Assert.AreEqual(SimpleWorkKind.Novel, reloaded.SearchSettings.DefaultSimpleWorkType);
                        Assert.AreEqual(WorkKind.Novel, reloaded.SearchSettings.WorkKind);
                        Assert.AreEqual(RankMode.DayR18Ai, reloaded.SearchSettings.RankOptions.IllustrationRankOption);
                        Assert.AreEqual(RankMode.WeekAi, reloaded.SearchSettings.RankOptions.NovelRankOption);

                        Assert.AreEqual(0xFF12AB34u, reloaded.NovelSettings.NovelFontColor);
                        Assert.AreEqual(0x80FEDCBAu, reloaded.NovelSettings.NovelBackground);
                        Assert.AreEqual(FontWeight.SemiBold, reloaded.NovelSettings.NovelFontWeight);
                        CollectionAssert.AreEqual(new[] { "Arial", "Consolas" }, reloaded.NovelSettings.NovelFontFamily);
                        Assert.AreEqual(22, reloaded.NovelSettings.NovelFontSize);
                        Assert.AreEqual(36, reloaded.NovelSettings.NovelLineHeight);
                        Assert.AreEqual(850, reloaded.NovelSettings.NovelMaxWidth);

                        // Verify LocalValueReset on NovelSettingsGroup entries (import and reset to defaults)
                        LocalSettingsEntryHelper.Initialize();
                        var targetAppSettings = new AppSettings();
                        var novelEntries = SettingsBuilder.CreateGroupList(targetAppSettings)
                            .NewGroup(static t => t.NovelSettings, static entries => entries
                                .Color(static t => t.NovelBackground)
                                .Color(static t => t.NovelFontColor)
                                .Font(static t => t.NovelFontFamily)
                                .Enum(static t => t.NovelFontWeight)
                                .Int(static t => t.NovelFontSize, 5, 100, 1)
                                .Int(static t => t.NovelLineHeight, 0, 150, 1)
                                .Int(static t => t.NovelMaxWidth, 50, 10000, 50))
                            .Build()[0];

                        foreach (var entry in novelEntries)
                            entry.LocalValueReset(reloaded);

                        Assert.AreEqual(0xFF12AB34u, targetAppSettings.NovelSettings.NovelFontColor);
                        Assert.AreEqual(0x80FEDCBAu, targetAppSettings.NovelSettings.NovelBackground);
                        Assert.AreEqual(FontWeight.SemiBold, targetAppSettings.NovelSettings.NovelFontWeight);
                        CollectionAssert.AreEqual(new[] { "Arial", "Consolas" }, targetAppSettings.NovelSettings.NovelFontFamily);
                        Assert.AreEqual(22, targetAppSettings.NovelSettings.NovelFontSize);
                        Assert.AreEqual(36, targetAppSettings.NovelSettings.NovelLineHeight);
                        Assert.AreEqual(850, targetAppSettings.NovelSettings.NovelMaxWidth);

                        var defaults = new AppSettings();
                        foreach (var entry in novelEntries)
                            entry.LocalValueReset(defaults);

                        Assert.AreEqual(defaults.NovelSettings.NovelFontColor, targetAppSettings.NovelSettings.NovelFontColor);
                        Assert.AreEqual(defaults.NovelSettings.NovelBackground, targetAppSettings.NovelSettings.NovelBackground);
                        Assert.AreEqual(defaults.NovelSettings.NovelFontWeight, targetAppSettings.NovelSettings.NovelFontWeight);
                        Assert.AreEqual(0, targetAppSettings.NovelSettings.NovelFontFamily.Count);
                        Assert.AreEqual(defaults.NovelSettings.NovelFontSize, targetAppSettings.NovelSettings.NovelFontSize);
                        Assert.AreEqual(defaults.NovelSettings.NovelLineHeight, targetAppSettings.NovelSettings.NovelLineHeight);
                        Assert.AreEqual(defaults.NovelSettings.NovelMaxWidth, targetAppSettings.NovelSettings.NovelMaxWidth);
                    }
                    finally
                    {
                        window.Close();
                        App.AppViewModel.AppSettings.SearchSettings = new();
                        App.AppViewModel.AppSettings.NovelSettings = new();
                    }
                }
            }
        });

    private static void AssertLocalGroupBaseline(SettingsPageViewModel vm)
    {
        Assert.AreEqual(6, vm.LocalGroups.Count);
        var novelHeader = Strings.AppSettingsSettingsGroupNovelHeader();
        Assert.IsFalse(vm.LocalGroups.Any(group => group.Header == novelHeader),
            "NovelSettingsGroup belongs only to NovelViewerPageViewModel.SettingsPage.");
    }

    private static BlockedUserRecord? FindBlockedUser(StorageEngine storage, long userId)
    {
        foreach (var record in storage.GetAllBlockedUsers())
        {
            if (record.Id == userId)
                return record;
        }
        return null;
    }

    private static async Task BringControlIntoViewAsync(Window window, Control control)
    {
        foreach (var scroll in control.GetVisualAncestors().OfType<ScrollViewer>())
        {
            if (scroll.Presenter is ScrollViewerPresenter presenter)
                presenter.IsBringIntoViewAnimationEnabled = false;
        }
        control.BringIntoView();
        await RenderAsync(window);
    }

    private static async Task OpenGroupAsync(Window window, NavigationPage settingsPage, SettingsMainView mainView, ISettingsGroup group)
    {
        var card = mainView.GetVisualDescendants().OfType<SettingsCard>()
            .Single(candidate => ReferenceEquals(candidate.DataContext, group));
        card.BringIntoView();
        await RenderAsync(window);
        card.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, card));
        await UntilAsync(() => settingsPage.CurrentPage is SettingsSubView);
        await RenderAsync(window);
    }

    private static async Task ExpandAllAndAuditBoundsAsync(Window window, SettingsSubView subView, string context)
    {
        foreach (var expander in subView.GetVisualDescendants().OfType<SettingsExpander>())
            expander.IsExpanded = true;
        await RenderAsync(window);

        foreach (var control in subView.GetVisualDescendants().OfType<Control>()
                     .Where(static c => c is TextBox or ComboBox or NumericUpDown or ToggleSwitch or TokenizingBox && c.IsEffectivelyVisible))
        {
            await BringControlIntoViewAsync(window, control);
            AssertWithinWindow(window, control, $"{context} -> {control.GetType().Name}({control.Name})");
        }
    }

    private static async Task VerifyTagCollectionEditorAsync(
        Window window,
        SettingsSubView subView,
        string token,
        ObservableCollection<string> targetCollection,
        string firstTag,
        string secondTag)
    {
        var expander = FindExpander(subView, token);
        var box = expander.GetVisualDescendants().OfType<TokenizingBox>().Single();
        await BringControlIntoViewAsync(window, box);

        var input = FocusTokenizingInput(box);
        window.KeyTextInput(firstTag);
        await RenderAsync(window);
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
        CollectionAssert.AreEqual(new[] { firstTag }, targetCollection.ToArray());

        // Duplicate must be ignored.
        Assert.IsTrue(input.Focus());
        window.KeyTextInput(firstTag);
        await RenderAsync(window);
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
        CollectionAssert.AreEqual(new[] { firstTag }, targetCollection.ToArray());

        // Add second token and remove it via token remove button.
        Assert.IsTrue(input.Focus());
        window.KeyTextInput(secondTag);
        await RenderAsync(window);
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
        CollectionAssert.AreEqual(new[] { firstTag, secondTag }, targetCollection.ToArray());
        AssertWithinWindow(window, box, $"{token} TokenizingBox");

        var removeButtons = box.GetVisualDescendants().OfType<Button>()
            .Where(static b => b.Classes.Contains("tokenizing-token-remove"))
            .ToArray();
        await BringControlIntoViewAsync(window, removeButtons[^1]);
        Click(window, removeButtons[^1]);
        await RenderAsync(window);
        CollectionAssert.AreEqual(new[] { firstTag }, targetCollection.ToArray());
    }

    private static TextBox FocusTokenizingInput(TokenizingBox box)
    {
        var input = box.GetVisualDescendants().OfType<AutoCompleteBox>().Single()
            .GetVisualDescendants().OfType<TextBox>().Single();
        Assert.IsTrue(input.Focus());
        return input;
    }

    private static SettingsExpander FindExpander(Visual root, string token) =>
        root.GetVisualDescendants().OfType<SettingsExpander>()
            .Single(e => e.DataContext is ISettingsEntry entry && entry.Token == token);

    private static EnumComboBox FindEnumComboBox(Visual root, string token) =>
        root.GetVisualDescendants().OfType<EnumComboBox>()
            .Single(c => c.DataContext is ISettingsEntry entry && entry.Token == token);

    private static ToggleSwitch FindToggleSwitch(Visual root, string token) =>
        root.GetVisualDescendants().OfType<ToggleSwitch>()
            .Single(t => t.DataContext is ISettingsEntry entry && entry.Token == token);

    private static NumericUpDown FindNumericUpDown(Visual root, string token) =>
        root.GetVisualDescendants().OfType<NumericUpDown>()
            .Single(n => n.DataContext is ISettingsEntry entry && entry.Token == token);

    private static void SelectEnum<TEnum>(EnumComboBox comboBox, TEnum value)
        where TEnum : struct, Enum
    {
        var item = comboBox.ItemsSource!.Cast<IReadOnlyStringPair<object>>()
            .Single(pair => Equals(pair.Value, value));
        comboBox.SelectedItem = item;
    }

    private static async Task ToggleAsync(Window window, ToggleSwitch toggle)
    {
        await BringControlIntoViewAsync(window, toggle);
        Assert.IsTrue(toggle.Focus(NavigationMethod.Tab));
        Press(window, Key.Space, PhysicalKey.Space);
        await RenderAsync(window);
    }

    private static async Task SetNumericTextAsync(Window window, NumericUpDown upDown, string text)
    {
        await BringControlIntoViewAsync(window, upDown);
        var editor = upDown.GetVisualDescendants().OfType<TextBox>().Single();
        Assert.IsTrue(editor.Focus());
        editor.SelectAll();
        window.KeyTextInput(text);
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
    }

    private static void Click(Window window, Control control)
    {
        var point = control.TranslatePoint(new Rect(control.Bounds.Size).Center, window)
            ?? throw new AssertFailedException($"Control {control.Name ?? control.GetType().Name} is detached from window.");
        var hit = window.InputHitTest(point);
        Assert.IsTrue(hit is Visual visual && (ReferenceEquals(visual, control) || visual.GetVisualAncestors().Contains(control)),
            $"Pointer hit {hit} instead of {control.Name ?? control.GetType().Name} at {point}.");
        window.MouseMove(point);
        window.MouseDown(point, MouseButton.Left);
        window.MouseUp(point, MouseButton.Left);
    }

    private static void AssertWithinWindow(Window window, Control control, string context)
    {
        var point = control.TranslatePoint(default, window);
        Assert.IsTrue(point is { } p
            && control.Bounds.Width > 0
            && p.X >= -1
            && p.X + control.Bounds.Width <= window.ClientSize.Width + 1,
            $"{context} exceeded window width {window.ClientSize.Width}: point={point}, bounds={control.Bounds}");
    }

    private static Color GetBrushColor(IBrush? brush) =>
        Assert.IsInstanceOfType<ISolidColorBrush>(brush).Color;

    private static double Contrast(IBrush? foreground, IBrush? background)
    {
        var first = Luminance(GetBrushColor(foreground));
        var second = Luminance(GetBrushColor(background));
        return (Math.Max(first, second) + 0.05) / (Math.Min(first, second) + 0.05);

        static double Luminance(Color color) =>
            0.2126 * Linear(color.R) + 0.7152 * Linear(color.G) + 0.0722 * Linear(color.B);

        static double Linear(byte value) =>
            value / 255d <= 0.04045 ? value / 255d / 12.92 : Math.Pow((value / 255d + 0.055) / 1.055, 2.4);
    }

    private static string CreateAuthJson(long userId) => $$"""
        {
          "access_token":"fixture-access-{{userId}}",
          "refresh_token":"fixture-refresh-{{userId}}",
          "expires_in":3600,
          "token_type":"bearer",
          "scope":"",
          "user":{
            "id":"{{userId}}",
            "name":"Fixture {{userId}}",
            "account":"fixture-{{userId}}",
            "mail_address":"",
            "is_premium":false,
            "x_restrict":0,
            "is_mail_authorized":true,
            "require_policy_agreement":false,
            "profile_image_urls":{"px_16x16":"","px_50x50":"","px_170x170":""}
          }
        }
        """;

    private static string CreateUserDetailJson(long userId, string name) =>
        NativeFixtureData.Serialize(SingleUserResponse.CreateDefault() with
        {
            User = User.CreateDefault() with
            {
                Id = userId,
                Name = name,
                Account = $"blocked_{userId}",
                ProfileImageUrls = new()
            },
            Profile = UserProfile.CreateDefault()
        });

    private static Task<PendingUserRequest> NextPendingAsync(Channel<PendingUserRequest> requests) =>
        requests.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(10));

    private sealed record PendingUserRequest(long UserId, CancellationToken Token)
    {
        public TaskCompletionSource<string> Response { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
    }
}
