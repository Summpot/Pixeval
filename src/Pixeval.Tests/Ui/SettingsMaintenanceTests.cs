using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Platform;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using CommunityToolkit.Avalonia.Controls;
using Mako.Global.Enum;
using Mako.Model;
using Material3Expressive.Components;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.AppManagement;
using Pixeval.AppManagement.Settings;
using Pixeval.Controls;
using Pixeval.Download;
using Pixeval.Extensions.Common;
using Pixeval.Extensions.Common.Settings;
using Pixeval.I18N;
using Pixeval.Models.Database;
using Pixeval.Models.Database.Managers;
using Pixeval.Models.Download;
using Pixeval.Models.Download.Tasks;
using Pixeval.Models.Extensions;
using Pixeval.Models.Home;
using Pixeval.Models.Navigation;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.Utilities.IO.Caching;
using Pixeval.ViewModels;
using Pixeval.Views.Login;
using Pixeval.Views.Settings;
using SharpYaml;
using static Pixeval.Tests.Ui.NovelReaderValidation;
using ContentDialog = Pixeval.Controls.ContentDialog;
using ContentDialogResult = Pixeval.Controls.ContentDialogResult;
using InfoBar = Pixeval.Controls.InfoBar;
using InfoBarMode = Pixeval.Controls.InfoBarMode;
using TabViewContainer = Pixeval.Views.ViewContainers.TabViewContainer;
using Version = System.Version;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class SettingsMaintenanceTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task SettingsPageNavigationCoversGroupsSubPagesSwitchAccountAndUnloadSave() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var extensionService = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
            var settingsGroups = (List<ExtensionSettingsGroup>) extensionService.SettingsGroups;
            var extensionHost = new TestExtensionHost();
            var extValues = App.AppViewModel.AppSettings.ExtensionSettings[extensionHost.ExtensionName] = new Dictionary<string, object?>();
            var hostModel = new ExtensionsHostModel(extensionHost, extValues);
            var extensionGroup = new ExtensionSettingsGroup(hostModel);
            var extensionSetting = new TestStringSettingsExtension("TestExtToken", "Test Extension Setting", "Initial");
            var extensionEntry = new ExtensionSettingsEntry<IStringSettingsExtension, string>(
                extensionSetting,
                "Initial",
                static ext => ext.GetDefaultValue(),
                extensionSetting.OnValueChanged);
            extensionGroup.Add(extensionEntry);
            settingsGroups.Add(extensionGroup);
            try
            {
                var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
                foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                    foreach (var width in new[] { 360, 1000 })
                    {
                        var settingsPage = new SettingsPage();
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
                            var mainView = settingsPage.CurrentPage as SettingsMainView
                                ?? throw new AssertFailedException("SettingsPage must initially push SettingsMainView.");
                            Assert.IsTrue(mainView.IsLoaded);
                            Assert.IsTrue(vm.LocalGroups.Count >= 6);
                            Assert.IsTrue(vm.Groups.Contains(extensionGroup));

                            foreach (var card in mainView.GetVisualDescendants().OfType<SettingsCard>().Where(static c => c.IsEffectivelyVisible))
                                AssertWithinWindow(window, card, $"SettingsMainView card {card.Header} ({theme.Key}-{width})");

                            foreach (var group in vm.Groups)
                            {
                                var card = mainView.GetVisualDescendants().OfType<SettingsCard>()
                                    .Single(candidate => ReferenceEquals(candidate.DataContext, group));
                                await ActivateSettingsCardAsync(window, card);
                                await UntilAsync(() => settingsPage.CurrentPage is SettingsSubView);
                                await RenderAsync(window);
                                var subView = (SettingsSubView) settingsPage.CurrentPage!;
                                Assert.AreEqual(group.Header, subView.Header?.ToString());
                                Assert.AreEqual(group.Count, subView.FindControl<ItemsControl>("ItemsControl")!.Items.Count);

                                // Expand nested SettingsExpanders so narrow-width wrapping is also audited.
                                foreach (var expander in subView.GetVisualDescendants().OfType<SettingsExpander>())
                                    expander.IsExpanded = true;
                                await RenderAsync(window);
                                foreach (var control in subView.GetVisualDescendants().OfType<Control>()
                                             .Where(static c => c is TextBox or ComboBox or NumericUpDown && c.IsEffectivelyVisible))
                                {
                                    control.BringIntoView();
                                    window.UpdateLayout();
                                    Dispatcher.UIThread.RunJobs();
                                    AssertWithinWindow(window, control, $"SettingsSubView {group.Header} control ({theme.Key}-{width})");
                                }

                                await NavigateBackAsync(window, settingsPage);
                                Assert.IsInstanceOfType<SettingsMainView>(settingsPage.CurrentPage);
                            }

                            await PushAndReturnAsync(window, settingsPage, mainView.FindControl<SettingsCard>("AboutPageCard")!, typeof(AboutPage));
                            await PushAndReturnAsync(window, settingsPage, mainView.FindControl<SettingsCard>("HelpPageCard")!, typeof(HelpPage));
                            await PushAndReturnAsync(window, settingsPage, mainView.FindControl<SettingsCard>("NavigationSettingsCard")!, typeof(NavigationSettingsPage));

                            var expectedSize = width == 360 ? 275 : 315;
                            var expectedExtValue = $"saved-{theme.Key}-{width}";
                            vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize = expectedSize;
                            extensionEntry.Value = expectedExtValue;

                            var switchCard = mainView.FindControl<SettingsCard>("SwitchAccountCard")!;
                            await ActivateSettingsCardAsync(window, switchCard);
                            await UntilAsync(() => host.Shell.SelectedPage is LoginPage);
                            Assert.AreEqual(typeof(LoginPage), host.LastPageType);
                            var afterSwitch = AppInfo.LoadAppSettings(logger)!;
                            Assert.AreEqual(expectedSize, afterSwitch.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                            Assert.AreEqual(expectedExtValue, afterSwitch.ExtensionSettings[extensionHost.ExtensionName][extensionSetting.Token]?.ToString());

                            host.CloseDestinationAndReturn();
                            await RenderAsync(window);
                            Assert.AreSame(settingsPage, host.Shell.SelectedPage);

                            // Exercise both ClosePage and Window.Close unload persistence without throwing.
                            var nextSize = expectedSize + 10;
                            vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize = nextSize;
                            if (width == 360)
                            {
                                host.Shell.ClosePage(settingsPage);
                                await RenderAsync(window);
                                Assert.IsFalse(host.Shell.Pages.Contains(settingsPage));
                            }
                            else
                            {
                                window.Close();
                            }

                            var afterClose = AppInfo.LoadAppSettings(logger)!;
                            Assert.AreEqual(nextSize, afterClose.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                        }
                        finally
                        {
                            window.Close();
                        }
                    }
            }
            finally
            {
                _ = settingsGroups.Remove(extensionGroup);
                _ = App.AppViewModel.AppSettings.ExtensionSettings.Remove(extensionHost.ExtensionName);
            }
        });

    [TestMethod]
    public Task ResetSettingsSupportsCancelFocusRestoreCloseDuringDialogAndConfirm() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var extensionService = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
            var settingsGroups = (List<ExtensionSettingsGroup>) extensionService.SettingsGroups;
            var extensionHost = new TestExtensionHost();
            var extValues = App.AppViewModel.AppSettings.ExtensionSettings[extensionHost.ExtensionName] = new Dictionary<string, object?>();
            var hostModel = new ExtensionsHostModel(extensionHost, extValues);
            var extensionGroup = new ExtensionSettingsGroup(hostModel);
            var extensionSetting = new TestStringSettingsExtension("ResetExtToken", "Reset Extension Setting", "ExtDefault");
            var extensionEntry = new ExtensionSettingsEntry<IStringSettingsExtension, string>(
                extensionSetting,
                "ExtDefault",
                static ext => ext.GetDefaultValue(),
                extensionSetting.OnValueChanged);
            extensionGroup.Add(extensionEntry);
            settingsGroups.Add(extensionGroup);

            const string customYaml = """
                newTab: Search
                header:
                  - page: Search
                footer:
                  - page: Settings
                """;
            var settingsPage = new SettingsPage();
            var host = new PageTestHost { Content = settingsPage };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                var vm = (SettingsPageViewModel) settingsPage.DataContext!;

                vm.AppSettings.ApplicationSettings.UseFileCache = false;
                vm.AppSettings.ApplicationSettings.HomePage.HomePageRows = 9;
                vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize = 275;
                vm.AppSettings.NetworkSettings.ProxySettings.Proxy = "http://localhost:8888";
                extensionEntry.Value = "ExtModified";
                App.AppViewModel.NavigationMenuYamlText = customYaml;
                App.AppViewModel.HomePageCards.Clear();
                App.AppViewModel.HomePageCards.Add(new HomePageCardLayout(HomePageCardSourceKind.WorkSearch, 0, 0));
                host.Shell.ReloadNavigation();
                Assert.AreEqual(1, host.Shell.HeaderNavigationItems.Count);

                var resetCard = mainView.FindControl<SettingsCard>("ResetDefaultSettingsCard")!;
                await ActivateSettingsCardAsync(window, resetCard);
                var dialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                // Re-clicking while confirmation is open must be blocked.
                resetCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, resetCard));
                await RenderAsync(window);
                Assert.AreEqual(1, window.GetVisualDescendants().OfType<ContentDialog>().Count());

                Press(window, Key.Escape, PhysicalKey.Escape);
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);

                Assert.IsFalse(vm.AppSettings.ApplicationSettings.UseFileCache);
                Assert.AreEqual(9, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(275, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                Assert.AreEqual("http://localhost:8888", vm.AppSettings.NetworkSettings.ProxySettings.Proxy);
                Assert.AreEqual("ExtModified", extensionEntry.Value);
                Assert.AreEqual(customYaml, App.AppViewModel.NavigationMenuYamlText);
                Assert.AreEqual(1, App.AppViewModel.HomePageCards.Count);
                Assert.AreSame(resetCard, window.FocusManager!.GetFocusedElement(), "Cancelling reset must restore focus to the reset card.");

                // Re-open via keyboard Enter on the focused reset card, then close tab mid-dialog.
                Press(window, Key.Enter, PhysicalKey.Enter);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                host.Shell.ClosePage(settingsPage);
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);

                Assert.IsFalse(vm.AppSettings.ApplicationSettings.UseFileCache);
                Assert.AreEqual(9, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(275, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                Assert.AreEqual("ExtModified", extensionEntry.Value);
                Assert.AreEqual(customYaml, App.AppViewModel.NavigationMenuYamlText);
                Assert.AreEqual(1, App.AppViewModel.HomePageCards.Count);

                // Re-open SettingsPage and confirm reset.
                var reopenedPage = new SettingsPage();
                host.Shell.NavigateTo(reopenedPage);
                await RenderAsync(window);
                var reopenedMain = (SettingsMainView) reopenedPage.CurrentPage!;
                var reopenedResetCard = reopenedMain.FindControl<SettingsCard>("ResetDefaultSettingsCard")!;
                await ActivateSettingsCardAsync(window, reopenedResetCard);
                var confirmDialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                var primaryButton = confirmDialog.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_PrimaryButton");
                await ActivateAsync(window, primaryButton);
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);

                var defaults = new AppSettings();
                Assert.AreEqual(defaults.ApplicationSettings.UseFileCache, vm.AppSettings.ApplicationSettings.UseFileCache);
                Assert.AreEqual(defaults.ApplicationSettings.HomePage.HomePageRows, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(defaults.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                Assert.AreEqual(defaults.NetworkSettings.ProxySettings.Proxy, vm.AppSettings.NetworkSettings.ProxySettings.Proxy);
                Assert.AreEqual("ExtDefault", extensionEntry.Value);
                Assert.AreEqual(NavigationMenuYaml.DefaultYaml, App.AppViewModel.NavigationMenuYamlText);
                Assert.AreEqual(HomePageCardsSettings.CreateDefaultCards().Count, App.AppViewModel.HomePageCards.Count);
                var expectedDefaultNav = NavigationYamlParser.ParseOrDefault(NavigationMenuYaml.DefaultYaml);
                Assert.AreEqual(expectedDefaultNav.HeaderItems.Count, host.Shell.HeaderNavigationItems.Count);
                Assert.AreEqual(expectedDefaultNav.FooterItems.Count, host.Shell.FooterNavigationItems.Count);
            }
            finally
            {
                _ = settingsGroups.Remove(extensionGroup);
                _ = App.AppViewModel.AppSettings.ExtensionSettings.Remove(extensionHost.ExtensionName);
                window.Close();
            }
        });

    [TestMethod]
    public Task ExportAndImportSettingsRoundTripHandlesLegacyCorruptCancelAndClose() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var provider = new SettingsStorageFixture();
            using var scope = AvaloniaLocator.EnterScope();
            AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(provider);

            var settingsPage = new SettingsPage();
            var host = new PageTestHost { Content = settingsPage };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                var exportCard = mainView.FindControl<SettingsCard>("ExportSettingsPlainTextCard")!;
                var importCard = mainView.FindControl<SettingsCard>("ImportSettingsPlaintextCard")!;

                vm.AppSettings.ApplicationSettings.HomePage.HomePageRows = 10;
                vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize = 310;
                vm.AppSettings.NetworkSettings.ProxySettings.ProxyType = ProxyType.Custom;
                vm.AppSettings.NetworkSettings.ProxySettings.Proxy = "http://127.0.0.1:8080";

                // Export: duplicate click blocked + cancel produces no toast.
                await ActivateSettingsCardAsync(window, exportCard);
                Assert.AreEqual(1, provider.SaveCalls);
                exportCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, exportCard));
                await RenderAsync(window);
                Assert.AreEqual(1, provider.SaveCalls, "Re-entrant export click must be blocked while picker is pending.");
                provider.CompleteSave(null);
                await RenderAsync(window);
                Assert.AreEqual(0, host.Notifications.Count());

                // Export: success round-trip.
                var exportedFile = new SettingsStorageFixture.StorageFile("exported.yaml");
                await ActivateSettingsCardAsync(window, exportCard);
                provider.CompleteSave(exportedFile);
                await UntilAsync(() => exportedFile.Disposed && exportedFile.OutputStream.Disposed);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                var exportedBytes = exportedFile.OutputStream.ToArray();
                Assert.IsTrue(exportedBytes.Length > 0);
                await DismissNotificationsAsync(window);

                // Mutate current settings so import restores them.
                vm.AppSettings.ApplicationSettings.HomePage.HomePageRows = 2;
                vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize = 150;
                vm.AppSettings.NetworkSettings.ProxySettings.ProxyType = ProxyType.System;
                vm.AppSettings.NetworkSettings.ProxySettings.Proxy = "";

                // Import: duplicate click blocked + cancel preserves current values.
                await ActivateSettingsCardAsync(window, importCard);
                Assert.AreEqual(1, provider.OpenCalls);
                importCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, importCard));
                await RenderAsync(window);
                Assert.AreEqual(1, provider.OpenCalls, "Re-entrant import click must be blocked while picker is pending.");
                provider.CompleteOpen([]);
                await RenderAsync(window);
                Assert.AreEqual(0, host.Notifications.Count());
                Assert.AreEqual(2, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);

                // Import: corrupt YAML shows error toast and keeps valid settings intact.
                var corruptFile = new SettingsStorageFixture.StorageFile("corrupt.yaml", "ApplicationSettings: [\n  broken");
                await ActivateSettingsCardAsync(window, importCard);
                provider.CompleteOpen([corruptFile]);
                await UntilAsync(() => corruptFile.Disposed && corruptFile.InputStream.Disposed);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Error));
                Assert.AreEqual(2, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(150, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                await DismissNotificationsAsync(window);

                // Import: empty YAML shows error toast and keeps valid settings intact.
                var emptyFile = new SettingsStorageFixture.StorageFile("empty.yaml", "");
                await ActivateSettingsCardAsync(window, importCard);
                provider.CompleteOpen([emptyFile]);
                await UntilAsync(() => emptyFile.Disposed && emptyFile.InputStream.Disposed);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Error));
                Assert.AreEqual(2, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                await DismissNotificationsAsync(window);

                // Import: exported YAML restores all exported values.
                var roundTripFile = new SettingsStorageFixture.StorageFile("roundtrip.yaml", exportedBytes);
                await ActivateSettingsCardAsync(window, importCard);
                provider.CompleteOpen([roundTripFile]);
                await UntilAsync(() => roundTripFile.Disposed && roundTripFile.InputStream.Disposed);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                Assert.AreEqual(10, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(310, vm.AppSettings.BrowsingExperienceSettings.ThumbnailLayout.IllustrationGridItemSize);
                Assert.AreEqual(ProxyType.Custom, vm.AppSettings.NetworkSettings.ProxySettings.ProxyType);
                Assert.AreEqual("http://127.0.0.1:8080", vm.AppSettings.NetworkSettings.ProxySettings.Proxy);
                await DismissNotificationsAsync(window);

                // Import: legacy flat YAML migrates cleanly.
                const string legacyYaml = """
                    ApplicationSettings:
                      LimitFileCacheSize: true
                      FileCacheSizeLimitInMegabytes: 456
                      HomePageRows: 7
                    NetworkSettings:
                      ProxyType: Custom
                      Proxy: http://localhost:9876
                    """;
                var legacyFile = new SettingsStorageFixture.StorageFile("legacy.yaml", legacyYaml);
                await ActivateSettingsCardAsync(window, importCard);
                provider.CompleteOpen([legacyFile]);
                await UntilAsync(() => legacyFile.Disposed && legacyFile.InputStream.Disposed);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                Assert.IsTrue(vm.AppSettings.ApplicationSettings.FileCache.LimitFileCacheSize);
                Assert.AreEqual(456, vm.AppSettings.ApplicationSettings.FileCache.FileCacheSizeLimitInMegabytes);
                Assert.AreEqual(7, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual("http://localhost:9876", vm.AppSettings.NetworkSettings.ProxySettings.Proxy);
                await DismissNotificationsAsync(window);

                // Close page while SaveFilePickerAsync is pending.
                await ActivateSettingsCardAsync(window, exportCard);
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                var lateExportPickerFile = new SettingsStorageFixture.StorageFile("late-picker.yaml");
                var notificationsBeforeLate = host.Notifications.Count();
                provider.CompleteSave(lateExportPickerFile);
                await UntilAsync(() => lateExportPickerFile.Disposed);
                await RenderAsync(window);
                Assert.AreEqual(0, lateExportPickerFile.OpenWriteCalls);
                Assert.AreEqual(notificationsBeforeLate, host.Notifications.Count());

                // Close page while OpenWriteAsync is pending.
                settingsPage = new SettingsPage();
                host.Shell.NavigateTo(settingsPage);
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;
                exportCard = mainView.FindControl<SettingsCard>("ExportSettingsPlainTextCard")!;
                await ActivateSettingsCardAsync(window, exportCard);
                var pendingWriteFile = new SettingsStorageFixture.StorageFile("pending-write.yaml")
                {
                    PendingOpenWrite = new TaskCompletionSource<Stream>(TaskCreationOptions.RunContinuationsAsynchronously)
                };
                provider.CompleteSave(pendingWriteFile);
                await UntilAsync(() => pendingWriteFile.OpenWriteCalls == 1);
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                notificationsBeforeLate = host.Notifications.Count();
                pendingWriteFile.PendingOpenWrite.SetResult(pendingWriteFile.OutputStream);
                await UntilAsync(() => pendingWriteFile.Disposed && pendingWriteFile.OutputStream.Disposed);
                await RenderAsync(window);
                Assert.AreEqual(0, pendingWriteFile.OutputStream.ToArray().Length);
                Assert.AreEqual(notificationsBeforeLate, host.Notifications.Count());

                // Close page while OpenFilePickerAsync is pending.
                settingsPage = new SettingsPage();
                host.Shell.NavigateTo(settingsPage);
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;
                vm = (SettingsPageViewModel) settingsPage.DataContext!;
                importCard = mainView.FindControl<SettingsCard>("ImportSettingsPlaintextCard")!;
                await ActivateSettingsCardAsync(window, importCard);
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                var lateImportPickerFile = new SettingsStorageFixture.StorageFile("late-import.yaml", "ApplicationSettings:\n  HomePage:\n    HomePageRows: 1\n");
                notificationsBeforeLate = host.Notifications.Count();
                provider.CompleteOpen([lateImportPickerFile]);
                await UntilAsync(() => lateImportPickerFile.Disposed);
                await RenderAsync(window);
                Assert.AreEqual(0, lateImportPickerFile.OpenReadCalls);
                Assert.AreEqual(7, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(notificationsBeforeLate, host.Notifications.Count());

                // Close page while OpenReadAsync is pending.
                settingsPage = new SettingsPage();
                host.Shell.NavigateTo(settingsPage);
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;
                vm = (SettingsPageViewModel) settingsPage.DataContext!;
                importCard = mainView.FindControl<SettingsCard>("ImportSettingsPlaintextCard")!;
                await ActivateSettingsCardAsync(window, importCard);
                var pendingReadFile = new SettingsStorageFixture.StorageFile("pending-read.yaml", "ApplicationSettings:\n  HomePage:\n    HomePageRows: 1\n")
                {
                    PendingOpenRead = new TaskCompletionSource<Stream>(TaskCreationOptions.RunContinuationsAsynchronously)
                };
                provider.CompleteOpen([pendingReadFile]);
                await UntilAsync(() => pendingReadFile.OpenReadCalls == 1);
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                notificationsBeforeLate = host.Notifications.Count();
                pendingReadFile.PendingOpenRead.SetResult(pendingReadFile.InputStream);
                await UntilAsync(() => pendingReadFile.Disposed && pendingReadFile.InputStream.Disposed);
                await RenderAsync(window);
                Assert.AreEqual(7, vm.AppSettings.ApplicationSettings.HomePage.HomePageRows);
                Assert.AreEqual(notificationsBeforeLate, host.Notifications.Count());
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    public Task CleanupButtonsClearOnlyTargetStoreAndIsolateCloseDuringCachePurge() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var history = App.AppViewModel.HistoryPersistHelper;
            await history.RestoreTask;

            var searchDb = App.AppViewModel.AppServiceProvider.GetRequiredService<SearchHistoryPersistentManager>();
            var browseDb = App.AppViewModel.AppServiceProvider.GetRequiredService<BrowseHistoryPersistentManager>();
            var downloadDb = App.AppViewModel.AppServiceProvider.GetRequiredService<DownloadHistoryPersistentManager>();

            const string cacheKey = "https://example.invalid/settings-cleanup-cache.png";
            using (var cacheBytes = new MemoryStream([1, 2, 3, 4]))
                Assert.AreEqual(FileCacheWriteResult.Success, CacheHelper.TryCacheStream(cacheKey, cacheBytes));
            Assert.IsTrue(Directory.GetFiles(CacheHelper.CachePath, "*.cache").Length > 0);

            history.AddSearchHistory("cleanup-isolated-query");
            Assert.IsTrue(history.SearchHistoryEntries.Count == 1 && searchDb.GetByValue("cleanup-isolated-query") is not null);

            var artwork = Illustration.CreateDefault() with
            {
                Id = 995100,
                Title = "Cleanup Browse Artwork",
                User = UserInfo.CreateDefault() with { Id = 900100, Name = "Creator" }
            };
            history.AddBrowseHistory(artwork);
            history.AddWatchLater(artwork);
            Assert.IsTrue(browseDb.Count > 0);

            var downloadPath = Path.Combine(AppInfo.TempFolder, "cleanup-download.png");
            var downloadGroup = new SingleImageDownloadTaskGroup(new DownloadHistoryEntry(downloadPath, artwork)
            {
                State = DownloadState.Completed
            });
            history.DownloadManager.QueueTask(downloadGroup);
            Assert.IsTrue(history.DownloadManager.QueuedTasks.Count > 0 && downloadDb.Count > 0);

            var settingsPage = new SettingsPage();
            var host = new PageTestHost { Content = settingsPage };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            SettingsMainView? mainView = null;
            try
            {
                window.Show();
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;

                // 1) Search history only
                await ActivateSettingsCardAsync(window, mainView.FindControl<SettingsCard>("DeleteSearchHistoriesCard")!);
                await RenderAsync(window);
                Assert.AreEqual(0, history.SearchHistoryEntries.Count);
                Assert.IsNull(searchDb.GetByValue("cleanup-isolated-query"));
                Assert.IsTrue(Directory.GetFiles(CacheHelper.CachePath, "*.cache").Length > 0);
                Assert.IsTrue(browseDb.Count > 0);
                Assert.IsTrue(history.DownloadManager.QueuedTasks.Count > 0 && downloadDb.Count > 0);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                await DismissNotificationsAsync(window);

                // 2) Browse history only
                var browseCard = mainView.FindControl<SettingsCard>("DeleteBrowseHistoriesCard")!;
                var clearExpander = mainView.GetVisualDescendants().OfType<SettingsExpander>()
                    .Single(expander => Equals(expander.Header, I18NManager.GetResource(SettingsMainViewResources.DeleteHistoriesEntry.Header)));
                clearExpander.IsExpanded = true;
                await RenderAsync(window);
                browseCard.BringIntoView();
                Assert.IsTrue(browseCard.Focus(NavigationMethod.Tab));
                Press(window, Key.Enter, PhysicalKey.Enter);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                var clearDialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                Assert.AreEqual(browseCard.Header, clearDialog.Title);
                browseCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, browseCard));
                await RenderAsync(window);
                Assert.AreSame(clearDialog, window.GetVisualDescendants().OfType<ContentDialog>().Single());
                Press(window, Key.Escape, PhysicalKey.Escape);
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);
                Assert.IsTrue(browseDb.Count > 0);
                Assert.IsFalse(host.Notifications.Any());
                Assert.AreSame(browseCard, window.FocusManager!.GetFocusedElement());

                Press(window, Key.Space, PhysicalKey.Space);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                clearDialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                await ActivateAsync(window, clearDialog.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_PrimaryButton"));
                await UntilAsync(() => browseDb.Count is 0);
                await RenderAsync(window);
                Assert.AreEqual(0, browseDb.Count);
                Assert.IsTrue(history.ContainsWatchLater(artwork));
                Assert.IsTrue(Directory.GetFiles(CacheHelper.CachePath, "*.cache").Length > 0);
                Assert.IsTrue(history.DownloadManager.QueuedTasks.Count > 0 && downloadDb.Count > 0);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                await DismissNotificationsAsync(window);

                // 3) Download history only
                await ActivateSettingsCardAsync(window, mainView.FindControl<SettingsCard>("DeleteDownloadHistoriesCard")!);
                await RenderAsync(window);
                Assert.AreEqual(0, history.DownloadManager.QueuedTasks.Count);
                Assert.AreEqual(0, downloadDb.Count);
                Assert.IsTrue(Directory.GetFiles(CacheHelper.CachePath, "*.cache").Length > 0);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                await DismissNotificationsAsync(window);

                // 4) Real file cache purge
                await ActivateSettingsCardAsync(window, mainView.FindControl<SettingsCard>("DeleteFileCacheCard")!);
                await UntilAsync(() => Directory.GetFiles(CacheHelper.CachePath, "*.cache").Length == 0);
                await RenderAsync(window);
                Assert.IsTrue(host.Notifications.Any(static n => n.Type == NotificationType.Success));
                await DismissNotificationsAsync(window);

                // 5) Duplicate click guard & close during cache purge
                var purgeGate = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
                var purgeCalls = 0;
                var purgeToken = CancellationToken.None;
                mainView.PurgeCacheAsyncHook = token =>
                {
                    purgeCalls++;
                    purgeToken = token;
                    return purgeGate.Task;
                };
                var cacheCard = mainView.FindControl<SettingsCard>("DeleteFileCacheCard")!;
                await ActivateSettingsCardAsync(window, cacheCard);
                Assert.AreEqual(1, purgeCalls);
                Assert.IsFalse(cacheCard.IsEnabled);
                cacheCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, cacheCard));
                await RenderAsync(window);
                Assert.AreEqual(1, purgeCalls, "Duplicate click while PurgeCacheAsync is pending must be ignored.");

                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                var notificationsBefore = host.Notifications.Count();
                Assert.IsTrue(purgeToken.IsCancellationRequested);
                purgeGate.SetResult(false);
                await RenderAsync(window);
                Assert.AreEqual(notificationsBefore, host.Notifications.Count(), "Closing during cache purge must suppress late ShowClearData.");

                // Closing the owner also cancels a pending browse-history confirmation.
                history.AddBrowseHistory(artwork);
                var reopenedPage = new SettingsPage();
                host.Shell.NavigateTo(reopenedPage);
                await RenderAsync(window);
                var reopenedMain = (SettingsMainView) reopenedPage.CurrentPage!;
                await ActivateSettingsCardAsync(window, reopenedMain.FindControl<SettingsCard>("DeleteBrowseHistoriesCard")!);
                Assert.IsTrue(window.GetVisualDescendants().OfType<ContentDialog>().Any());
                host.Shell.ClosePage(reopenedPage);
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);
                Assert.IsTrue(browseDb.Count > 0);
                Assert.AreEqual(notificationsBefore, host.Notifications.Count());
            }
            finally
            {
                if (mainView is not null)
                    mainView.PurgeCacheAsyncHook = null;
                window.Close();
            }
        });

    [TestMethod]
    public Task IncompleteCacheCleanupShowsAnErrorAndAllowsRetry() =>
        UiTestSession.RunAsync(TestContext, async directory =>
        {
            // A regular file at the cache directory path fails deterministically on all platforms.
            var path = Path.Combine(directory, "cache-path");
            await File.WriteAllTextAsync(path, "keep");
            var cache = new FileCache(path);
            var page = new SettingsPage();
            var host = new PageTestHost { Content = page };
            var window = new Window { Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var main = (SettingsMainView) page.CurrentPage!;
                main.PurgeCacheAsyncHook = cache.TryPurgeAsync;
                var card = main.FindControl<SettingsCard>("DeleteFileCacheCard")!;
                await ActivateSettingsCardAsync(window, card);
                await UntilAsync(() => card.IsEnabled && host.Notifications.Any());
                var error = host.Notifications.Single();
                Assert.AreEqual(NotificationType.Error, error.Type);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.DeleteFileCacheEntry.Incomplete), error.Title);
                Assert.AreEqual("keep", await File.ReadAllTextAsync(path));
                await DismissNotificationsAsync(window);

                File.Delete(path);
                Directory.CreateDirectory(path);
                await File.WriteAllTextAsync(Path.Combine(path, "retry.cache"), "cache entry");
                await ActivateSettingsCardAsync(window, card);
                await UntilAsync(() => card.IsEnabled && host.Notifications.Any());
                Assert.AreEqual(NotificationType.Success, host.Notifications.Single().Type);
                Assert.IsEmpty(Directory.GetFileSystemEntries(path));
            }
            finally
            {
                host.Shell.ClosePage(page);
                window.Close();
            }
        });

    [TestMethod]
    public Task UpdateCheckReleaseNotesVelopackStatesAndCloseIsolationWorkOffline() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var versioning = AppInfo.AppVersion;
            var settingsPage = new SettingsPage();
            var host = new PageTestHost { Content = settingsPage };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var mainView = (SettingsMainView) settingsPage.CurrentPage!;
                var infoBar = mainView.FindControl<InfoBar>("UpdateStatusInfoBar")!;
                var checkButton = mainView.FindControl<Button>("CheckForUpdateButton")!;
                var releaseHyperlink = mainView.FindControl<HyperlinkButton>("ReleaseNotesHyperlink")!;

                // 1) UpToDate (non-Velopack)
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = false,
                    GetReleaseModelsAsync = _ => Task.FromResult<IReadOnlyList<AppReleaseModel>?>(
                    [
                        new AppReleaseModel(versioning.CurrentVersion, "Current release note", null)
                    ])
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => checkButton.IsEnabled);
                await RenderAsync(window);
                Assert.AreEqual(InfoBarMode.Success, infoBar.Mode);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.IsUpToDate), infoBar.Text);
                Assert.IsFalse(window.GetVisualDescendants().OfType<ContentDialog>().Any());

                // 2) MajorUpdate (non-Velopack acknowledgement dialog)
                var majorVersion = new Version(versioning.CurrentVersion.Major + 1, 0, 0, 0);
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = false,
                    GetReleaseModelsAsync = _ => Task.FromResult<IReadOnlyList<AppReleaseModel>?>(
                    [
                        new AppReleaseModel(majorVersion, "# Major Update\n\nHighlights", null)
                    ])
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                await RenderAsync(window);
                Assert.AreEqual(InfoBarMode.Warning, infoBar.Mode);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.UpdateAvailable.Major), infoBar.Text);
                var majorDialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                Assert.AreEqual(SettingsPage.GetReleaseTitle(majorVersion), majorDialog.Title?.ToString());
                Assert.IsInstanceOfType<MarkdownBox>(majorDialog.Content);
                Assert.AreEqual("# Major Update\n\nHighlights", ((MarkdownBox) majorDialog.Content!).Markdown);
                await ActivateAsync(window, majorDialog.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_PrimaryButton"));
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any() && checkButton.IsEnabled);

                // 3) ReleaseNotesHyperlink loading + duplicate block + populated dialog
                versioning.ResetTestState();
                var releaseNotesGate = new TaskCompletionSource<IReadOnlyList<AppReleaseModel>?>(TaskCreationOptions.RunContinuationsAsynchronously);
                var releaseNotesCalls = 0;
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = false,
                    GetReleaseModelsAsync = _ =>
                    {
                        releaseNotesCalls++;
                        return releaseNotesGate.Task;
                    }
                };
                await ActivateAsync(window, releaseHyperlink);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                Assert.AreEqual(1, releaseNotesCalls);
                releaseHyperlink.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, releaseHyperlink));
                await RenderAsync(window);
                Assert.AreEqual(1, window.GetVisualDescendants().OfType<ContentDialog>().Count());
                var notesDialog = window.GetVisualDescendants().OfType<ContentDialog>().Single();
                Assert.IsInstanceOfType<ProgressBar>(notesDialog.Content);
                releaseNotesGate.SetResult([new AppReleaseModel(versioning.CurrentVersion, "Current version markdown notes", null)]);
                await UntilAsync(() => notesDialog.Content is MarkdownBox);
                Assert.AreEqual(SettingsPage.ReleaseTitle, notesDialog.Title?.ToString());
                Assert.AreEqual("Current version markdown notes", ((MarkdownBox) notesDialog.Content!).Markdown);
                await ActivateAsync(window, notesDialog.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_PrimaryButton"));
                await UntilAsync(() => !window.GetVisualDescendants().OfType<ContentDialog>().Any());

                // 4) Velopack MinorUpdate progress + UpdateDownloadReadyFormatted + late progress isolation
                versioning.ResetTestState();
                var minorVersion = new Version(versioning.CurrentVersion.Major, versioning.CurrentVersion.Minor + 1, 0, 0);
                var downloadGate = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
                Action<int>? capturedProgress = null;
                CancellationToken downloadToken = default;
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = true,
                    PendingUpdateVersion = minorVersion,
                    CheckVelopackUpdateAsync = _ => Task.FromResult<AppReleaseModel?>(new AppReleaseModel(minorVersion, "Minor notes", null)),
                    DownloadUpdateAsync = (progress, token) =>
                    {
                        capturedProgress = progress;
                        downloadToken = token;
                        return downloadGate.Task;
                    }
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => capturedProgress is not null);
                Assert.IsFalse(checkButton.IsEnabled);
                checkButton.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, checkButton));
                await RenderAsync(window);
                Assert.AreEqual(InfoBarMode.Info, infoBar.Mode);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadProgressFormatted, 0), infoBar.Text);

                capturedProgress!(45);
                await UntilAsync(() => infoBar.Text == I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadProgressFormatted, 45));
                Assert.AreEqual(InfoBarMode.Info, infoBar.Mode);

                downloadGate.SetResult(true);
                await UntilAsync(() => checkButton.IsEnabled);
                capturedProgress(99);
                await RenderAsync(window);
                var expectedReady = I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadReadyFormatted, minorVersion);
                Assert.AreEqual(InfoBarMode.Success, infoBar.Mode);
                Assert.AreEqual(expectedReady, infoBar.Text);
                Assert.IsTrue(host.Notifications.Any(n => n.Type == NotificationType.Success && n.Title == expectedReady));
                await DismissNotificationsAsync(window);

                // 5) Velopack download exception -> Error InfoBar + error toast
                versioning.ResetTestState();
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = true,
                    CheckVelopackUpdateAsync = _ => Task.FromResult<AppReleaseModel?>(new AppReleaseModel(minorVersion, "Minor notes", null)),
                    DownloadUpdateAsync = (_, _) => Task.FromException<bool>(new HttpRequestException("Fixed download error"))
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => checkButton.IsEnabled);
                await RenderAsync(window);
                Assert.AreEqual(InfoBarMode.Error, infoBar.Mode);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadFailed), infoBar.Text);
                Assert.IsTrue(host.Notifications.Any(static n =>
                    n.Type == NotificationType.Error
                    && n.Title == I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadFailed)
                    && n.Message == "Fixed download error"));
                await DismissNotificationsAsync(window);

                // 6) Close SettingsPage mid-release-notes
                versioning.ResetTestState();
                var closedNotesGate = new TaskCompletionSource<IReadOnlyList<AppReleaseModel>?>(TaskCreationOptions.RunContinuationsAsynchronously);
                CancellationToken notesToken = default;
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = false,
                    GetReleaseModelsAsync = token =>
                    {
                        notesToken = token;
                        return closedNotesGate.Task;
                    }
                };
                await ActivateAsync(window, releaseHyperlink);
                await UntilAsync(() => window.GetVisualDescendants().OfType<ContentDialog>().Any());
                infoBar.Text = "sentinel-before-notes-close";
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                Assert.IsTrue(notesToken.IsCancellationRequested);
                Assert.IsFalse(window.GetVisualDescendants().OfType<ContentDialog>().Any());
                closedNotesGate.SetResult([new AppReleaseModel(versioning.CurrentVersion, "Late notes", null)]);
                await RenderAsync(window);
                Assert.AreEqual("sentinel-before-notes-close", infoBar.Text);

                // 7) Close SettingsPage mid-check
                versioning.ResetTestState();
                settingsPage = new SettingsPage();
                host.Shell.NavigateTo(settingsPage);
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;
                infoBar = mainView.FindControl<InfoBar>("UpdateStatusInfoBar")!;
                checkButton = mainView.FindControl<Button>("CheckForUpdateButton")!;
                var midCheckGate = new TaskCompletionSource<AppReleaseModel?>(TaskCreationOptions.RunContinuationsAsynchronously);
                CancellationToken checkToken = default;
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = true,
                    CheckVelopackUpdateAsync = token =>
                    {
                        checkToken = token;
                        return midCheckGate.Task;
                    }
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => checkToken != default);
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                Assert.IsTrue(checkToken.IsCancellationRequested);
                var infoBeforeLateCheck = infoBar.Text;
                var notificationsBeforeLateCheck = host.Notifications.Count();
                midCheckGate.SetResult(new AppReleaseModel(majorVersion, "Late update", null));
                await RenderAsync(window);
                Assert.AreEqual(infoBeforeLateCheck, infoBar.Text);
                Assert.AreEqual(notificationsBeforeLateCheck, host.Notifications.Count());
                Assert.IsFalse(window.GetVisualDescendants().OfType<ContentDialog>().Any());

                // 8) Close SettingsPage mid-download
                versioning.ResetTestState();
                settingsPage = new SettingsPage();
                host.Shell.NavigateTo(settingsPage);
                await RenderAsync(window);
                mainView = (SettingsMainView) settingsPage.CurrentPage!;
                infoBar = mainView.FindControl<InfoBar>("UpdateStatusInfoBar")!;
                checkButton = mainView.FindControl<Button>("CheckForUpdateButton")!;
                var midDownloadGate = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
                Action<int>? midDownloadProgress = null;
                CancellationToken midDownloadToken = default;
                versioning.TestSeam = new Versioning.VersioningTestSeam
                {
                    UsesVelopack = true,
                    CheckVelopackUpdateAsync = _ => Task.FromResult<AppReleaseModel?>(new AppReleaseModel(minorVersion, "Minor notes", null)),
                    DownloadUpdateAsync = (progress, token) =>
                    {
                        midDownloadProgress = progress;
                        midDownloadToken = token;
                        return midDownloadGate.Task;
                    }
                };
                await ActivateAsync(window, checkButton);
                await UntilAsync(() => midDownloadProgress is not null);
                midDownloadProgress!(33);
                await UntilAsync(() => infoBar.Text == I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadProgressFormatted, 33));
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);
                Assert.IsTrue(midDownloadToken.IsCancellationRequested);
                var notificationsBeforeLateDownload = host.Notifications.Count();
                midDownloadProgress(88);
                midDownloadGate.SetResult(true);
                await RenderAsync(window);
                Assert.AreEqual(I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadProgressFormatted, 33), infoBar.Text);
                Assert.AreEqual(notificationsBeforeLateDownload, host.Notifications.Count());
            }
            finally
            {
                versioning.ResetTestState();
                window.Close();
            }
        });

    [TestMethod]
    public Task UserBasicInfoPresenterRendersTokensContrastBindingsAndTrimming() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var presenter = new UserBasicInfoPresenter
            {
                Width = 180,
                User = new SampleUserBasicInfo
                {
                    Id = 123456,
                    Name = "Very Long Creator Display Name With Unicode 测试用户名 ABCDEFGHIJKLMNOPQRSTUVWXYZ",
                    Account = "very_long_pixiv_account_handle_0123456789",
                    AvatarPath = "https://example.invalid/avatar-test.png"
                }
            };
            var surface = new MaterialSurface
            {
                Padding = new Thickness(16),
                Child = presenter
            };

            var host = new PageTestHost
            {
                Content = new StackPanel
                {
                    Margin = new Thickness(16),
                    Children = { surface }
                }
            };
            var window = new Window
            {
                Width = 360,
                Height = 240,
                RequestedThemeVariant = ThemeVariant.Light,
                Content = host.Shell
            };
            try
            {
                window.Show();
                await RenderAsync(window);

                var avatar = presenter.GetVisualDescendants().OfType<AvatarImage>().Single();
                var textBlocks = presenter.GetVisualDescendants().OfType<TextBlock>().ToArray();
                Assert.AreEqual(2, textBlocks.Length);
                var displayNameBlock = textBlocks[0];
                var accountBlock = textBlocks[1];

                Assert.AreEqual("https://example.invalid/avatar-test.png", Source.GetCache(avatar));
                Assert.AreEqual(presenter.User!.Name, presenter.UserDisplayName);
                Assert.AreEqual($"@{presenter.User.Account}", presenter.AccountDisplay);
                Assert.AreEqual(TextTrimming.CharacterEllipsis, displayNameBlock.TextTrimming);
                Assert.AreEqual(TextTrimming.CharacterEllipsis, accountBlock.TextTrimming);
                Assert.IsTrue(displayNameBlock.TextLayout.TextLines.Any(static line => line.HasCollapsed),
                    "Long UserDisplayName must trim with ellipsis inside constrained width.");
                Assert.IsTrue(accountBlock.TextLayout.TextLines.Any(static line => line.HasCollapsed),
                    "Long AccountDisplay must trim with ellipsis inside constrained width.");

                var lightAccountColor = GetBrushColor(accountBlock.Foreground);
                Assert.IsTrue(accountBlock.TryFindResource(MaterialTokens.Sys.Color.OnSurfaceVariant, ThemeVariant.Light, out var lightToken));
                Assert.AreEqual((Color) lightToken!, lightAccountColor);
                Assert.IsTrue(Contrast(displayNameBlock.Foreground, surface.Background) >= 4.5);
                Assert.IsTrue(Contrast(accountBlock.Foreground, surface.Background) >= 4.5);
                using (var lightFrame = window.CaptureRenderedFrame())
                    Assert.IsNotNull(lightFrame);

                window.RequestedThemeVariant = ThemeVariant.Dark;
                await RenderAsync(window);
                var darkAccountColor = GetBrushColor(accountBlock.Foreground);
                Assert.IsTrue(accountBlock.TryFindResource(MaterialTokens.Sys.Color.OnSurfaceVariant, ThemeVariant.Dark, out var darkToken));
                Assert.AreEqual((Color) darkToken!, darkAccountColor);
                Assert.AreNotEqual(lightAccountColor, darkAccountColor);
                Assert.IsTrue(Contrast(displayNameBlock.Foreground, surface.Background) >= 4.5);
                Assert.IsTrue(Contrast(accountBlock.Foreground, surface.Background) >= 4.5);
                using (var darkFrame = window.CaptureRenderedFrame())
                    Assert.IsNotNull(darkFrame);

                // Blank name falls back to numeric ID; blank avatar falls back to ImageNotAvailablePath.
                presenter.User = new SampleUserBasicInfo
                {
                    Id = 789012,
                    Name = "   ",
                    Account = "",
                    AvatarPath = ""
                };
                await RenderAsync(window);
                Assert.AreEqual("789012", presenter.UserDisplayName);
                Assert.AreEqual("", presenter.AccountDisplay);
                Assert.AreEqual(AppInfo.ImageNotAvailablePath, Source.GetCache(avatar));

                presenter.User = null;
                await RenderAsync(window);
                Assert.AreEqual("", presenter.UserDisplayName);
                Assert.AreEqual("", presenter.AccountDisplay);
                Assert.AreEqual(AppInfo.ImageNotAvailablePath, Source.GetCache(avatar));
            }
            finally
            {
                window.Close();
            }
        });

    private static async Task PushAndReturnAsync(Window window, NavigationPage settingsPage, SettingsCard card, Type expectedPageType)
    {
        await ActivateSettingsCardAsync(window, card);
        await UntilAsync(() => settingsPage.CurrentPage?.GetType() == expectedPageType);
        await Task.Delay(350);
        await RenderAsync(window);
        Assert.AreEqual(expectedPageType, settingsPage.CurrentPage!.GetType());
        await NavigateBackAsync(window, settingsPage);
        Assert.IsInstanceOfType<SettingsMainView>(settingsPage.CurrentPage);
    }

    private static async Task NavigateBackAsync(Window window, NavigationPage navigationPage)
    {
        var sourcePageType = navigationPage.CurrentPage?.GetType().Name ?? "<null>";
        var backButton = navigationPage.GetVisualDescendants().OfType<Button>()
            .Single(static button => button.Name == "PART_BackButton");
        Assert.IsTrue(backButton.IsEffectivelyVisible && backButton.IsEffectivelyEnabled);
        await ActivateAsync(window, backButton);
        try
        {
            await UntilAsync(() => navigationPage.CurrentPage is SettingsMainView);
        }
        catch (TimeoutException ex)
        {
            throw new AssertFailedException(
                $"Timed out navigating back from {sourcePageType} at {window.Width} ({window.ActualThemeVariant}). "
                + $"Current={navigationPage.CurrentPage?.GetType().Name}, StackDepth={navigationPage.StackDepth}, "
                + $"IsBackVisible={navigationPage.IsBackButtonEffectivelyVisible}, Focused={window.FocusManager?.GetFocusedElement()?.GetType().Name}.",
                ex);
        }

        await RenderAsync(window);
    }

    private static async Task ActivateSettingsCardAsync(Window window, SettingsCard card)
    {
        card.BringIntoView();
        await RenderAsync(window);
        card.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, card));
        await RenderAsync(window);
    }

    private static async Task DismissNotificationsAsync(Window window)
    {
        await RenderAsync(window);
        foreach (var card in window.GetVisualDescendants().OfType<NotificationCard>().ToArray())
        {
            if (!card.IsClosing)
            {
                var close = card.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_CloseButton");
                Assert.IsTrue(close.Focus(NavigationMethod.Tab));
                Press(window, Key.Space, PhysicalKey.Space);
            }
            await UntilAsync(() => !window.GetVisualDescendants().Contains(card));
        }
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

    private sealed record SampleUserBasicInfo : UserBasicInfo
    {
        public string AvatarPath { get; init; } = "";

        public override string AvatarUrl => AvatarPath;
    }

    private sealed class TestExtensionHost : IExtensionsHost
    {
        public string GetExtensionName() => "Settings Test Extension";
        public string GetAuthorName() => "Test Author";
        public string GetExtensionLink() => "https://example.invalid/ext";
        public string GetHelpLink() => "";
        public string GetDescription() => "Test extension host for settings reset/navigation.";
        public string GetSdkVersion() => ExtensionService.CurrentVersion;
        public string GetVersion() => "1.0.0";
        public IExtension[] GetExtensions(out int returnCount) { returnCount = 0; return []; }
        public byte[]? GetIcon(out int returnCount) { returnCount = 0; return null; }
        public void Initialize(string cultureName, string tempDirectory, string extensionDirectory, ILogger logger) { }
    }

    private sealed class TestStringSettingsExtension(string token, string label, string defaultValue) : IStringSettingsExtension
    {
        private readonly string _defaultValue = defaultValue;

        public string GetToken() => token;
        public string GetLabel() => label;
        public string GetDescription() => "";
        public string? GetDescriptionUri() => null;
        public FluentIcons.Common.Symbol GetIcon() => default;
        public string GetDefaultValue() => _defaultValue;
        public string? GetPlaceholder() => null;
        public SettingsType GetSettingsType() => SettingsType.String;
        public string CurrentValue { get; private set; } = defaultValue;
        public void OnValueChanged(string value) => CurrentValue = value;
        public void OnExtensionLoaded() { }
        public void OnExtensionUnloaded() { }
    }

    private sealed class SettingsStorageFixture : IStorageProvider, IStorageProviderFactory
    {
        private TaskCompletionSource<IStorageFile?>? _pendingSave;
        private TaskCompletionSource<IReadOnlyList<IStorageFile>>? _pendingOpen;

        public int SaveCalls { get; private set; }
        public int OpenCalls { get; private set; }
        public bool CanOpen => true;
        public bool CanSave => true;
        public bool CanPickFolder => false;

        public IStorageProvider CreateProvider(TopLevel topLevel) => this;

        public Task<IStorageFile?> SaveFilePickerAsync(FilePickerSaveOptions options)
        {
            if (_pendingSave is not null)
                throw new InvalidOperationException("Save picker already pending.");
            SaveCalls++;
            _pendingSave = new(TaskCreationOptions.RunContinuationsAsynchronously);
            return _pendingSave.Task;
        }

        public Task<IReadOnlyList<IStorageFile>> OpenFilePickerAsync(FilePickerOpenOptions options)
        {
            if (_pendingOpen is not null)
                throw new InvalidOperationException("Open picker already pending.");
            OpenCalls++;
            _pendingOpen = new(TaskCreationOptions.RunContinuationsAsynchronously);
            return _pendingOpen.Task;
        }

        public void CompleteSave(IStorageFile? file)
        {
            var pending = _pendingSave ?? throw new InvalidOperationException("No save picker pending.");
            _pendingSave = null;
            pending.SetResult(file);
        }

        public void CompleteOpen(IReadOnlyList<IStorageFile> files)
        {
            var pending = _pendingOpen ?? throw new InvalidOperationException("No open picker pending.");
            _pendingOpen = null;
            pending.SetResult(files);
        }

        public async Task<SaveFilePickerResult> SaveFilePickerWithResultAsync(FilePickerSaveOptions options) =>
            new() { File = await SaveFilePickerAsync(options) };

        public async Task<OpenFilePickerResult> OpenFilePickerWithResultAsync(FilePickerOpenOptions options) =>
            new() { Files = await OpenFilePickerAsync(options) };

        public Task<IReadOnlyList<IStorageFolder>> OpenFolderPickerAsync(FolderPickerOpenOptions options) => throw new NotSupportedException();
        public Task<IStorageBookmarkFile?> OpenFileBookmarkAsync(string bookmark) => throw new NotSupportedException();
        public Task<IStorageBookmarkFolder?> OpenFolderBookmarkAsync(string bookmark) => throw new NotSupportedException();
        public Task<IStorageFile?> TryGetFileFromPathAsync(Uri filePath) => throw new NotSupportedException();
        public Task<IStorageFolder?> TryGetFolderFromPathAsync(Uri folderPath) => throw new NotSupportedException();
        public Task<IStorageFolder?> TryGetWellKnownFolderAsync(WellKnownFolder wellKnownFolder) => throw new NotSupportedException();

        internal sealed class StorageFile : IStorageFile
        {
            public StorageFile(string name, string? inputText = null)
                : this(name, inputText is null ? null : Encoding.UTF8.GetBytes(inputText))
            {
            }

            public StorageFile(string name, byte[]? inputBytes)
            {
                Name = name;
                Path = new($"file:///m3e-fixture/{name}");
                InputStream = inputBytes is null ? new TrackedMemoryStream([]) : new TrackedMemoryStream(inputBytes);
            }

            public bool Disposed { get; private set; }
            public int OpenWriteCalls { get; private set; }
            public int OpenReadCalls { get; private set; }
            public TaskCompletionSource<Stream>? PendingOpenWrite { get; init; }
            public TaskCompletionSource<Stream>? PendingOpenRead { get; init; }
            public TrackedMemoryStream OutputStream { get; } = new();
            public TrackedMemoryStream InputStream { get; }
            public string Name { get; }
            public Uri Path { get; }
            public bool CanBookmark => false;

            public Task<Stream> OpenWriteAsync()
            {
                OpenWriteCalls++;
                return PendingOpenWrite?.Task ?? Task.FromResult<Stream>(OutputStream);
            }

            public Task<Stream> OpenReadAsync()
            {
                OpenReadCalls++;
                InputStream.Position = 0;
                return PendingOpenRead?.Task ?? Task.FromResult<Stream>(InputStream);
            }

            public void Dispose() => Disposed = true;
            public Task<StorageItemProperties> GetBasicPropertiesAsync() => throw new NotSupportedException();
            public Task<string?> SaveBookmarkAsync() => throw new NotSupportedException();
            public Task<IStorageFolder?> GetParentAsync() => throw new NotSupportedException();
            public Task DeleteAsync() => throw new NotSupportedException();
            public Task<IStorageItem?> MoveAsync(IStorageFolder destination) => throw new NotSupportedException();
        }

        internal sealed class TrackedMemoryStream : MemoryStream
        {
            public TrackedMemoryStream()
            {
            }

            public TrackedMemoryStream(byte[] buffer)
                : base(buffer)
            {
            }

            public bool Disposed { get; private set; }

            protected override void Dispose(bool disposing)
            {
                if (disposing)
                    Disposed = true;
                base.Dispose(disposing);
            }
        }
    }
}
