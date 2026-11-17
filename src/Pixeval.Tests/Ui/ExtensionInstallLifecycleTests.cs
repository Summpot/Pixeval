using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Text;
using System.Threading.Tasks;
using AutoSettingsPage;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Platform;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Input.Raw;
using Avalonia.Interactivity;
using Avalonia.Platform;
using Avalonia.Platform.Storage;
using Avalonia.Platform.Surfaces;
using Avalonia.Rendering.Composition;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using CommunityToolkit.Avalonia.Controls;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Extensions.Common;
using Pixeval.Localization;
using Pixeval.Services.Background;
using Pixeval.Services.Core;
using Pixeval.Utilities;
using Pixeval.Views.Settings;
using static Pixeval.Tests.Ui.NovelReaderValidation;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class ExtensionInstallLifecycleTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task PickerCancelAndDuplicateClickAreBlockedWhilePending() => UiTestSession.RunAsync(TestContext, async _ =>
    {
        var storage = new ExtensionStorageProvider();
        using var scope = AvaloniaLocator.EnterScope();
        AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 1000, Height = 800, RequestedThemeVariant = ThemeVariant.Light, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
            Assert.IsTrue(addButton.IsEffectivelyEnabled);

            await ActivateCommandBarButtonAsync(window, page.FindControl<CommandBar>("ManagementCommandBar")!, addButton);
            Assert.AreEqual(1, storage.Calls, "Activating Add Extensions must open exactly one file picker.");
            Assert.IsNotNull(storage.Options);
            Assert.IsTrue(storage.Options.AllowMultiple);
            Assert.IsTrue(page.IsInstallingExtensions);
            Assert.IsFalse(addButton.IsEnabled);
            Assert.IsFalse(addButton.IsEffectivelyEnabled);

            var point = addButton.TranslatePoint(new Rect(addButton.Bounds.Size).Center, window)!.Value;
            window.MouseMove(point);
            window.MouseDown(point, MouseButton.Left);
            window.MouseUp(point, MouseButton.Left);
            addButton.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            await RenderAsync(window);
            Assert.AreEqual(1, storage.Calls, "Duplicate activation must not open a second picker while one is pending.");

            storage.Complete([]);
            await UntilAsync(() => !page.IsInstallingExtensions);
            await RenderAsync(window);
            Assert.IsTrue(addButton.IsEnabled);
            Assert.IsTrue(addButton.IsEffectivelyEnabled);
            Assert.IsEmpty(host.Notifications);
            Assert.IsEmpty(Directory.EnumerateFileSystemEntries(AppInfo.ExtensionsFolder));

            await ActivateCommandBarButtonAsync(window, page.FindControl<CommandBar>("ManagementCommandBar")!, addButton);
            Assert.AreEqual(2, storage.Calls, "Cancelling the picker restores Add Extensions availability.");
            storage.Complete([]);
            await UntilAsync(() => !page.IsInstallingExtensions);
            await RenderAsync(window);
            Assert.IsTrue(addButton.IsEffectivelyEnabled);
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    [DataRow("closePage")]
    [DataRow("closeAll")]
    [DataRow("closeWindow")]
    public Task ClosingPageOrWindowWhilePickerIsPendingStopsLateCompletion(string closeMode) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var storage = new ExtensionStorageProvider();
        using var scope = AvaloniaLocator.EnterScope();
        AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

        var sourceDir = Path.Combine(directory, "sources");
        Directory.CreateDirectory(sourceDir);
        var ext = ExtensionService.NativeLibraryExtension ?? ".dll";
        var zipPath = Path.Combine(sourceDir, "late-ext.zip");
        CreateZip(zipPath, [($"late-ext/host{ext}", CreateHostMarkerBytes("late"))]);
        var txtPath = Path.Combine(sourceDir, "late-notes.txt");
        File.WriteAllText(txtPath, "late unsupported file");

        var zipStorageFile = new LocalStorageFile(zipPath);
        var txtStorageFile = new LocalStorageFile(txtPath);

        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
            await ActivateCommandBarButtonAsync(window, page.FindControl<CommandBar>("ManagementCommandBar")!, addButton);
            Assert.AreEqual(1, storage.Calls);
            Assert.IsTrue(page.IsInstallingExtensions);

            switch (closeMode)
            {
                case "closePage":
                    host.Shell.ClosePage(page);
                    break;
                case "closeAll":
                    host.Shell.CloseAllPages();
                    break;
                case "closeWindow":
                    window.Close();
                    break;
                default:
                    throw new ArgumentOutOfRangeException(nameof(closeMode));
            }

            storage.Complete([zipStorageFile, txtStorageFile]);
            await UntilAsync(() => zipStorageFile.Disposed && txtStorageFile.Disposed);
            await Task.Delay(100);
            Dispatcher.UIThread.RunJobs();

            Assert.IsFalse(page.IsInstallingExtensions);
            Assert.IsEmpty(Directory.EnumerateFileSystemEntries(AppInfo.ExtensionsFolder),
                "Late picker completion after closing must not copy or extract files.");
            Assert.IsEmpty(service.HostModels);
            Assert.IsEmpty(host.Notifications,
                "Late picker completion after closing must not notify a closed container.");
        }
        finally
        {
            if (storage.HasPending)
                storage.Complete([]);
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task ReloadingWhilePickerIsPendingIsolatesLateCompletionFromNewAttempt() => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var storage = new ExtensionStorageProvider();
        using var scope = AvaloniaLocator.EnterScope();
        AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

        var sourceDir = Path.Combine(directory, "sources");
        Directory.CreateDirectory(sourceDir);
        var lateTxtPath = Path.Combine(sourceDir, "stale.txt");
        File.WriteAllText(lateTxtPath, "stale");
        var lateFile = new LocalStorageFile(lateTxtPath);

        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            var bar = page.FindControl<CommandBar>("ManagementCommandBar")!;
            var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
            await ActivateCommandBarButtonAsync(window, bar, addButton);
            var firstPicker = storage.TakePending();

            host.Content = null;
            await RenderAsync(window);
            Assert.IsFalse(page.IsInstallingExtensions);

            host.Content = page;
            await RenderAsync(window);
            Assert.IsTrue(addButton.IsEffectivelyEnabled);

            await ActivateCommandBarButtonAsync(window, bar, addButton);
            var secondPicker = storage.TakePending();
            Assert.IsTrue(page.IsInstallingExtensions);

            firstPicker.SetResult([lateFile]);
            await UntilAsync(() => lateFile.Disposed);
            await RenderAsync(window);

            Assert.IsTrue(page.IsInstallingExtensions, "Stale completion from the previous attach must not clear the new install state.");
            Assert.IsEmpty(host.Notifications, "Stale completion must not emit errors on the reloaded page.");

            secondPicker.SetResult([]);
            await UntilAsync(() => !page.IsInstallingExtensions);
            await RenderAsync(window);
            Assert.IsTrue(addButton.IsEffectivelyEnabled);
            Assert.IsEmpty(host.Notifications);
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task SingleNativeLibraryInstallCoversMissingPathUnsupportedDuplicateLockAndInvalidBinary() => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var ext = ExtensionService.NativeLibraryExtension;
        Assert.IsNotNull(ext, "Desktop UI tests require a supported native library extension.");

        var storage = new ExtensionStorageProvider();
        using var scope = AvaloniaLocator.EnterScope();
        AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

        var sourceDir = Path.Combine(directory, "sources");
        Directory.CreateDirectory(sourceDir);

        var virtualFile = new NonLocalStorageFile($"virtual{ext}", new Uri("content://pixeval-test/virtual" + ext));
        var missingPath = Path.Combine(sourceDir, $"missing{ext}");
        var missingFile = new LocalStorageFile(missingPath);
        var txtPath = Path.Combine(sourceDir, "notes.txt");
        File.WriteAllText(txtPath, "unsupported");
        var txtFile = new LocalStorageFile(txtPath);

        var existingTargetPath = Path.Combine(AppInfo.ExtensionsFolder, $"duplicate{ext}");
        File.WriteAllText(existingTargetPath, "original-sentinel-bytes");
        var duplicateSourcePath = Path.Combine(sourceDir, $"duplicate{ext}");
        File.WriteAllText(duplicateSourcePath, "new-overwrite-attempt");
        var duplicateFile = new LocalStorageFile(duplicateSourcePath);

        var corruptSourcePath = Path.Combine(sourceDir, $"corrupt{ext}");
        File.WriteAllBytes(corruptSourcePath, CreateHostMarkerBytes("corrupt-native"));
        var corruptFile = new LocalStorageFile(corruptSourcePath);

        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 1000, Height = 800, RequestedThemeVariant = ThemeVariant.Dark, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            var bar = page.FindControl<CommandBar>("ManagementCommandBar")!;
            var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;

            await PickAndWaitAsync([virtualFile, missingFile]);
            var loadFailedTitle = Strings.ExtensionsPageExtensionLoadFailed();
            var notifications = host.Notifications.ToArray();
            Assert.HasCount(2, notifications);
            Assert.IsTrue(notifications.All(n => n.Type == NotificationType.Error && n.Title == loadFailedTitle));
            Assert.AreEqual($"virtual{ext}", notifications[0].Message);
            Assert.AreEqual($"missing{ext}", notifications[1].Message);
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([txtFile]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(loadFailedTitle, notifications[0].Title);
            Assert.AreEqual("notes.txt", notifications[0].Message);
            Assert.IsFalse(File.Exists(Path.Combine(AppInfo.ExtensionsFolder, "notes.txt")));
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([duplicateFile]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(Strings.ExtensionsPageExtensionFileExistedError(), notifications[0].Title);
            Assert.AreEqual($"duplicate{ext}", notifications[0].Message);
            Assert.AreEqual("original-sentinel-bytes", File.ReadAllText(existingTargetPath),
                "Duplicate native library install must not overwrite an existing file.");
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([corruptFile]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications, "Invalid native library install must report a single ExtensionLoadFailed error.");
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(loadFailedTitle, notifications[0].Title);
            Assert.AreEqual($"corrupt{ext}", notifications[0].Message);
            Assert.IsEmpty(service.HostModels);
            await DismissNotificationsAsync(window);

            if (OperatingSystem.IsWindows())
            {
                var lockedPath = Path.Combine(sourceDir, $"locked{ext}");
                File.WriteAllText(lockedPath, "locked-source");
                using var lockStream = new FileStream(lockedPath, FileMode.Open, FileAccess.ReadWrite, FileShare.None);
                await PickAndWaitAsync([new LocalStorageFile(lockedPath)]);
                notifications = host.Notifications.ToArray();
                Assert.HasCount(1, notifications,
                    "CopyTo failure must continue without invoking LoadExtension and emitting a duplicate error.");
                Assert.AreEqual(NotificationType.Error, notifications[0].Type);
                Assert.AreEqual(loadFailedTitle, notifications[0].Title);
                Assert.IsTrue(notifications[0].Message?.StartsWith($"locked{ext}:", StringComparison.Ordinal));
                Assert.IsFalse(File.Exists(Path.Combine(AppInfo.ExtensionsFolder, $"locked{ext}")));
                await DismissNotificationsAsync(window);
            }

            async Task PickAndWaitAsync(IReadOnlyList<IStorageFile> picked)
            {
                await ActivateCommandBarButtonAsync(window, bar, addButton);
                storage.Complete(picked);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);
            }
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task ZipInstallCoversNoHostCorruptMidExtractionFailureDuplicatesAndInvalidBinary() => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var ext = ExtensionService.NativeLibraryExtension;
        Assert.IsNotNull(ext);

        var storage = new ExtensionStorageProvider();
        using var scope = AvaloniaLocator.EnterScope();
        AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

        var sourceDir = Path.Combine(directory, "sources");
        Directory.CreateDirectory(sourceDir);

        var emptyZipPath = Path.Combine(sourceDir, "empty.zip");
        CreateZip(emptyZipPath, []);

        var noHostZipPath = Path.Combine(sourceDir, "nohost.zip");
        CreateZip(noHostZipPath, [
            ("readme.txt", Encoding.UTF8.GetBytes("no extension here")),
            ($"sub/helper{ext}", Encoding.UTF8.GetBytes("regular native library without entry point marker"))
        ]);

        var corruptZipPath = Path.Combine(sourceDir, "corrupt.zip");
        File.WriteAllBytes(corruptZipPath, Encoding.UTF8.GetBytes("not a zip archive"));

        var partialZipPath = Path.Combine(sourceDir, "partial.zip");
        CreateMidExtractionCorruptZip(partialZipPath, ext);

        var dupTopDir = Path.Combine(AppInfo.ExtensionsFolder, "dup-top");
        Directory.CreateDirectory(dupTopDir);
        var dupTopSentinel = Path.Combine(dupTopDir, "existing.txt");
        File.WriteAllText(dupTopSentinel, "keep-top");
        var dupTopZipPath = Path.Combine(sourceDir, "dup-top.zip");
        CreateZip(dupTopZipPath, [
            ($"dup-top/host{ext}", CreateHostMarkerBytes("dup-top")),
            ("dup-top/existing.txt", Encoding.UTF8.GetBytes("overwrite-top"))
        ]);

        var dupFlatDir = Path.Combine(AppInfo.ExtensionsFolder, "dup-flat");
        Directory.CreateDirectory(dupFlatDir);
        var dupFlatSentinel = Path.Combine(dupFlatDir, "existing.txt");
        File.WriteAllText(dupFlatSentinel, "keep-flat");
        var dupFlatZipPath = Path.Combine(sourceDir, "dup-flat.zip");
        CreateZip(dupFlatZipPath, [
            ($"host{ext}", CreateHostMarkerBytes("dup-flat")),
            ("existing.txt", Encoding.UTF8.GetBytes("overwrite-flat"))
        ]);

        var invalidBinZipPath = Path.Combine(sourceDir, "invalid-bin.zip");
        CreateZip(invalidBinZipPath, [
            ($"invalid-bin/bad{ext}", CreateHostMarkerBytes("invalid-bin")),
            ("invalid-bin/readme.txt", Encoding.UTF8.GetBytes("metadata"))
        ]);

        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 360, Height = 800, RequestedThemeVariant = ThemeVariant.Light, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            var bar = page.FindControl<CommandBar>("ManagementCommandBar")!;
            var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
            var noExtWarning = Strings.ExtensionsPageZipContainsNoExtension();
            var loadFailedTitle = Strings.ExtensionsPageExtensionLoadFailed();
            var existedError = Strings.ExtensionsPageExtensionFileExistedError();

            await PickAndWaitAsync([new LocalStorageFile(emptyZipPath), new LocalStorageFile(noHostZipPath)]);
            var notifications = host.Notifications.ToArray();
            Assert.HasCount(2, notifications);
            Assert.IsTrue(notifications.All(n => n.Type == NotificationType.Warning && n.Title == noExtWarning));
            Assert.AreEqual("empty.zip", notifications[0].Message);
            Assert.AreEqual("nohost.zip", notifications[1].Message);
            Assert.IsFalse(Directory.Exists(Path.Combine(AppInfo.ExtensionsFolder, "empty")));
            Assert.IsFalse(Directory.Exists(Path.Combine(AppInfo.ExtensionsFolder, "nohost")));
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([new LocalStorageFile(corruptZipPath)]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(loadFailedTitle, notifications[0].Title);
            Assert.IsTrue(notifications[0].Message?.StartsWith("corrupt.zip:", StringComparison.Ordinal));
            Assert.IsFalse(Directory.Exists(Path.Combine(AppInfo.ExtensionsFolder, "corrupt")));
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([new LocalStorageFile(partialZipPath)]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(loadFailedTitle, notifications[0].Title);
            Assert.IsTrue(notifications[0].Message?.StartsWith("partial.zip:", StringComparison.Ordinal));
            Assert.IsFalse(Directory.Exists(Path.Combine(AppInfo.ExtensionsFolder, "partial")),
                "A failed zip extraction must clean up any newly created partial directory.");
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([new LocalStorageFile(dupTopZipPath)]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(existedError, notifications[0].Title);
            Assert.AreEqual("dup-top.zip", notifications[0].Message);
            Assert.AreEqual("keep-top", File.ReadAllText(dupTopSentinel));
            Assert.IsFalse(File.Exists(Path.Combine(dupTopDir, $"host{ext}")));
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([new LocalStorageFile(dupFlatZipPath)]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(existedError, notifications[0].Title);
            Assert.AreEqual("dup-flat.zip", notifications[0].Message);
            Assert.AreEqual("keep-flat", File.ReadAllText(dupFlatSentinel));
            Assert.IsFalse(File.Exists(Path.Combine(dupFlatDir, $"host{ext}")));
            await DismissNotificationsAsync(window);

            await PickAndWaitAsync([new LocalStorageFile(invalidBinZipPath)]);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Error, notifications[0].Type);
            Assert.AreEqual(loadFailedTitle, notifications[0].Title);
            Assert.AreEqual("invalid-bin.zip", notifications[0].Message);
            Assert.IsTrue(File.Exists(Path.Combine(AppInfo.ExtensionsFolder, "invalid-bin", $"bad{ext}")));
            Assert.IsEmpty(service.HostModels);
            await DismissNotificationsAsync(window);

            async Task PickAndWaitAsync(IReadOnlyList<IStorageFile> picked)
            {
                await ActivateCommandBarButtonAsync(window, bar, addButton);
                storage.Complete(picked);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);
            }
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task ZipInstallWithPinnedNativeFixtureLoadsHostAndPersistsSettings()
    {
        var fixture = Environment.GetEnvironmentVariable("PIXEVAL_TEST_EXTENSION_FIXTURE");
        if (string.IsNullOrEmpty(fixture))
            Assert.Inconclusive("Set PIXEVAL_TEST_EXTENSION_FIXTURE to the pinned native fixture library.");
        Assert.IsTrue(File.Exists(fixture), $"Pinned native fixture library was not found: {fixture}");

        return UiTestSession.RunAsync(TestContext, async directory =>
        {
            var storage = new ExtensionStorageProvider();
            using var scope = AvaloniaLocator.EnterScope();
            AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

            var sourceDir = Path.Combine(directory, "sources");
            Directory.CreateDirectory(sourceDir);
            var zipPath = Path.Combine(sourceDir, "cpp-demo-package.zip");
            var fixtureName = Path.GetFileName(fixture);
            CreateZip(zipPath, [($"cpp-demo/{fixtureName}", await File.ReadAllBytesAsync(fixture))]);

            var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
            Assert.IsEmpty(service.HostModels);

            var page = new ExtensionsPage();
            var host = new PageTestHost { Content = page };
            var window = new Window { Width = 1000, Height = 850, RequestedThemeVariant = ThemeVariant.Light, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var bar = page.FindControl<CommandBar>("ManagementCommandBar")!;
                var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;

                await ActivateCommandBarButtonAsync(window, bar, addButton);
                storage.Complete([new LocalStorageFile(zipPath)]);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);

                var notifications = host.Notifications.ToArray();
                Assert.HasCount(1, notifications);
                Assert.AreEqual(NotificationType.Success, notifications[0].Type);
                Assert.AreEqual(Strings.ExtensionsPageExtensionLoadedSuccessfully(), notifications[0].Title);
                Assert.AreEqual("cpp-demo-package.zip", notifications[0].Message);

                Assert.HasCount(1, service.HostModels);
                var model = service.HostModels[0];
                Assert.AreEqual("Pixeval C++ SDK Demo", model.Name);
                Assert.AreEqual("cpp-demo", model.UninstallTargetRelativePath);
                await DismissNotificationsAsync(window);

                var card = page.GetVisualDescendants().OfType<SettingsCard>()
                    .Single(c => ReferenceEquals(c.DataContext, model));
                var toggle = card.GetVisualDescendants().OfType<ToggleSwitch>().Single();
                Assert.IsTrue(toggle.IsChecked is true);
                Assert.IsTrue(toggle.Focus());
                Press(window, Key.Space, PhysicalKey.Space);
                await RenderAsync(window);
                Assert.IsFalse(model.IsActive);

                var group = service.SettingsGroups.Single(g => g.Model == model);
                var stringEntry = group.OfType<ISingleValueSettingsEntry<string>>().Single();
                stringEntry.Value = "zip-persisted-setting";
                foreach (var entry in group)
                    entry.ValueSaving(model.Values);

                var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
                AppInfo.SaveAppSettings(App.AppViewModel.AppSettings);
                var reloaded = AppInfo.LoadAppSettings(logger)!;
                Assert.IsFalse(((System.Text.Json.JsonElement) reloaded.ExtensionSettings[model.Name][nameof(ExtensionsHostModel.IsActive)]!).GetBoolean());
                Assert.AreEqual("zip-persisted-setting", reloaded.ExtensionSettings[model.Name][stringEntry.Token]?.ToString());

                await ActivateCommandBarButtonAsync(window, bar, addButton);
                storage.Complete([new LocalStorageFile(zipPath)]);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);
                notifications = host.Notifications.ToArray();
                Assert.HasCount(1, notifications);
                Assert.AreEqual(NotificationType.Error, notifications[0].Type);
                Assert.AreEqual(Strings.ExtensionsPageExtensionFileExistedError(), notifications[0].Title);
                Assert.HasCount(1, service.HostModels);
            }
            finally
            {
                host.Shell.CloseAllPages();
                window.Close();
            }
        });
    }

    [TestMethod]
    public Task LauncherActionsOpenExtensionsFolderAndExtensionHelpLink() => UiTestSession.RunAsync(TestContext, async _ =>
    {
        var launcher = new TestLauncher();
        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var model = new ExtensionsHostModel(new ManagedFixtureHost(ExtensionService.CurrentVersion, "https://example.invalid/ext-help"), [])
        {
            UninstallTargetRelativePath = "launcher-fixture",
            HostLibraryPath = Path.Combine(AppInfo.ExtensionsFolder, "launcher-fixture", "fixture.dll")
        };
        service.HostModels.Add(model);

        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var windowImpl = new LauncherWindowImpl(
            AvaloniaLocator.Current.GetRequiredService<IWindowingPlatform>().CreateWindow(),
            launcher);
        var window = new Window(windowImpl) { Width = 1000, Height = 800, Content = host.Shell };
        try
        {
            window.Show();
            await RenderLauncherWindowAsync(window);

            var management = page.FindControl<CommandBar>("ManagementCommandBar")!;
            var openButton = FindCommandBarButton(management, Strings.ExtensionsPageOpenExtensionsButtonLabel());
            await ActivateViaInputAsync(window, windowImpl, management, openButton);

            Assert.HasCount(1, launcher.LaunchedFiles);
            Assert.IsInstanceOfType<IStorageFolder>(launcher.LaunchedFiles[0]);
            Assert.AreEqual(
                Path.TrimEndingDirectorySeparator(Path.GetFullPath(AppInfo.ExtensionsFolder)),
                Path.TrimEndingDirectorySeparator(Path.GetFullPath(launcher.LaunchedFiles[0].TryGetLocalPath()!)),
                ignoreCase: OperatingSystem.IsWindows());

            var card = page.GetVisualDescendants().OfType<SettingsCard>()
                .Single(c => ReferenceEquals(c.DataContext, model));
            var cardBar = card.GetVisualDescendants().OfType<CommandBar>().Single();
            var helpButton = FindCommandBarButton(cardBar, Strings.ExtensionsPageExtensionsHelpButtonLabel());
            Assert.IsTrue(helpButton.IsVisible);
            await ActivateViaInputAsync(window, windowImpl, cardBar, helpButton);

            Assert.HasCount(1, launcher.LaunchedUris);
            Assert.AreEqual(new Uri("https://example.invalid/ext-help"), launcher.LaunchedUris[0]);
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task UninstallAllExtensionsHandlesZeroAndSchedulesLoadedHostsForStartupDeletion() => UiTestSession.RunAsync(TestContext, async _ =>
    {
        var ext = ExtensionService.NativeLibraryExtension ?? ".dll";
        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();

        var page = new ExtensionsPage();
        var host = new PageTestHost { Content = page };
        var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);

            var management = page.FindControl<CommandBar>("ManagementCommandBar")!;
            var uninstallAllButton = FindCommandBarButton(management,
                Strings.ExtensionsPageUninstallAllExtensionsButtonLabel());

            await ActivateCommandBarButtonAsync(window, management, uninstallAllButton);
            var notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Information, notifications[0].Type);
            Assert.AreEqual(Strings.ExtensionsPageNoExtensionsToUninstall(), notifications[0].Title);
            await DismissNotificationsAsync(window);

            var currentDir = Path.Combine(AppInfo.ExtensionsFolder, "current-ext");
            Directory.CreateDirectory(currentDir);
            var currentPath = Path.Combine(currentDir, $"current{ext}");
            await File.WriteAllBytesAsync(currentPath, CreateHostMarkerBytes("current"));

            Assert.AreEqual(ExtensionHostLoadResult.Loaded,
                service.TryLoadHostInstanceWithResult(
                    new ManagedFixtureHost(ExtensionService.CurrentVersion, ""),
                    currentPath,
                    logger,
                    out var model,
                    out string? _));
            Assert.IsNotNull(model);
            Assert.IsFalse(model.IsPendingUninstall);

            await ActivateCommandBarButtonAsync(window, management, uninstallAllButton);
            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Information, notifications[0].Type);
            Assert.AreEqual(
                Strings.ExtensionsPageMarkedExtensionsPendingUninstallFormatted(count: 1),
                notifications[0].Title);
            Assert.IsTrue(model.IsPendingUninstall);
            CollectionAssert.Contains(
                App.AppViewModel.AppSettings.PendingExtensionUninstallTargets.ToArray(),
                "current-ext");
            Assert.IsTrue(File.Exists(currentPath), "Scheduling uninstall must not delete files before restart.");

            var reloadedSettings = AppInfo.LoadAppSettings(logger)!;
            CollectionAssert.Contains(reloadedSettings.PendingExtensionUninstallTargets.ToArray(), "current-ext");

            using var restartedService = new ExtensionService(logger, reloadedSettings, loadInstalledHosts: true);
            Assert.IsFalse(Directory.Exists(currentDir), "Startup reload must delete scheduled uninstall directory.");
            Assert.IsEmpty(reloadedSettings.PendingExtensionUninstallTargets);
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task UninstallOutdatedExtensionsWarnsOnceSchedulesRuntimeOutdatedAndDeletesOnStartup() => UiTestSession.RunAsync(TestContext, async _ =>
    {
        var ext = ExtensionService.NativeLibraryExtension ?? ".dll";
        var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
        var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();

        var emptyPage = new ExtensionsPage();
        var host = new PageTestHost { Content = emptyPage };
        var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
        try
        {
            window.Show();
            await RenderAsync(window);
            Assert.IsEmpty(host.Notifications, "No outdated warning should appear when OutDateExtensionHostsCount is 0.");

            var management = emptyPage.FindControl<CommandBar>("ManagementCommandBar")!;
            var uninstallOutdatedButton = FindCommandBarButton(management,
                Strings.ExtensionsPageUninstallOutdatedExtensionsButtonLabel());
            await ActivateCommandBarButtonAsync(window, management, uninstallOutdatedButton);
            var notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Information, notifications[0].Type);
            Assert.AreEqual(Strings.ExtensionsPageNoOutdatedExtensionsToUninstall(), notifications[0].Title);
            await DismissNotificationsAsync(window);

            var rootOutdatedPath = Path.Combine(AppInfo.ExtensionsFolder, $"outdated-single{ext}");
            await File.WriteAllBytesAsync(rootOutdatedPath, CreateHostMarkerBytes("outdated-single"));

            var zipOutdatedDir = Path.Combine(AppInfo.ExtensionsFolder, "outdated-zip");
            Directory.CreateDirectory(zipOutdatedDir);
            var zipOutdatedPath = Path.Combine(zipOutdatedDir, $"outdated{ext}");
            await File.WriteAllBytesAsync(zipOutdatedPath, CreateHostMarkerBytes("outdated-zip"));

            var currentDir = Path.Combine(AppInfo.ExtensionsFolder, "current-keep");
            Directory.CreateDirectory(currentDir);
            var currentPath = Path.Combine(currentDir, $"current{ext}");
            await File.WriteAllBytesAsync(currentPath, CreateHostMarkerBytes("current-keep"));

            Assert.AreEqual(ExtensionHostLoadResult.OutdatedSdk,
                service.TryLoadHostInstanceWithResult(
                    new ManagedFixtureHost("0.9.0", ""),
                    rootOutdatedPath,
                    logger,
                    out ExtensionsHostModel? _,
                    out var version1));
            Assert.AreEqual("0.9.0", version1);

            Assert.AreEqual(ExtensionHostLoadResult.OutdatedSdk,
                service.TryLoadHostInstanceWithResult(
                    new ManagedFixtureHost("0.9.1", ""),
                    zipOutdatedPath,
                    logger,
                    out ExtensionsHostModel? _,
                    out var version2));
            Assert.AreEqual("0.9.1", version2);

            Assert.AreEqual(ExtensionHostLoadResult.Loaded,
                service.TryLoadHostInstanceWithResult(
                    new ManagedFixtureHost(ExtensionService.CurrentVersion, ""),
                    currentPath,
                    logger,
                    out var currentModel,
                    out string? _));
            Assert.IsNotNull(currentModel);
            Assert.AreEqual(2, service.OutDateExtensionHostsCount);

            var outdatedPage = new ExtensionsPage();
            host.Content = outdatedPage;
            await RenderAsync(window);

            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Warning, notifications[0].Type);
            Assert.AreEqual(
                Strings.ExtensionsPageSomeExtensionsOutdatedFormatted(count: 2),
                notifications[0].Title);
            await DismissNotificationsAsync(window);

            host.Content = null;
            await RenderAsync(window);
            host.Content = outdatedPage;
            await RenderAsync(window);
            Assert.IsEmpty(host.Notifications, "OnLoaded outdated warning must be shown only once per ExtensionsPage instance.");

            management = outdatedPage.FindControl<CommandBar>("ManagementCommandBar")!;
            uninstallOutdatedButton = FindCommandBarButton(management,
                Strings.ExtensionsPageUninstallOutdatedExtensionsButtonLabel());
            await ActivateCommandBarButtonAsync(window, management, uninstallOutdatedButton);

            notifications = host.Notifications.ToArray();
            Assert.HasCount(1, notifications);
            Assert.AreEqual(NotificationType.Information, notifications[0].Type);
            Assert.AreEqual(
                Strings.ExtensionsPageMarkedOutdatedExtensionsPendingUninstallFormatted(count: 2),
                notifications[0].Title);
            Assert.IsFalse(currentModel.IsPendingUninstall);

            var reloadedSettings = AppInfo.LoadAppSettings(logger)!;
            CollectionAssert.AreEquivalent(
                new[] { $"outdated-single{ext}", "outdated-zip" },
                reloadedSettings.PendingExtensionUninstallTargets.ToArray());

            using var restartedService = new ExtensionService(logger, reloadedSettings, loadInstalledHosts: true);
            Assert.IsFalse(File.Exists(rootOutdatedPath), "Startup reload must delete outdated single-library target.");
            Assert.IsFalse(Directory.Exists(zipOutdatedDir), "Startup reload must delete outdated folder target.");
            Assert.IsTrue(File.Exists(currentPath), "Startup reload must preserve up-to-date extensions.");
            Assert.IsEmpty(reloadedSettings.PendingExtensionUninstallTargets);
        }
        finally
        {
            host.Shell.CloseAllPages();
            window.Close();
        }
    });

    [TestMethod]
    public Task RuntimeOutdatedNativeExtensionInstallIsTrackedAndDeletedOnRestart()
    {
        var fixture = Environment.GetEnvironmentVariable("PIXEVAL_TEST_EXTENSION_FIXTURE");
        if (string.IsNullOrEmpty(fixture))
            Assert.Inconclusive("Set PIXEVAL_TEST_EXTENSION_FIXTURE to the pinned native fixture library.");
        Assert.IsTrue(File.Exists(fixture), $"Pinned native fixture library was not found: {fixture}");

        return UiTestSession.RunAsync(TestContext, async directory =>
        {
            var ext = Path.GetExtension(fixture);
            var storage = new ExtensionStorageProvider();
            using var scope = AvaloniaLocator.EnterScope();
            AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

            var sourceDir = Path.Combine(directory, "sources");
            Directory.CreateDirectory(sourceDir);
            var singleSource = Path.Combine(sourceDir, $"outdated-native{ext}");
            File.Copy(fixture, singleSource);
            var zipSource = Path.Combine(sourceDir, "outdated-native-zip.zip");
            CreateZip(zipSource, [($"outdated-native-dir/{Path.GetFileName(fixture)}", await File.ReadAllBytesAsync(fixture))]);

            var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            service.ExpectedSdkVersion = "99.0.0";

            var page = new ExtensionsPage();
            var host = new PageTestHost { Content = page };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);

                var management = page.FindControl<CommandBar>("ManagementCommandBar")!;
                var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
                await ActivateCommandBarButtonAsync(window, management, addButton);
                storage.Complete([new LocalStorageFile(singleSource), new LocalStorageFile(zipSource)]);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);

                var notifications = host.Notifications.ToArray();
                var expectedOutdatedTitle = Strings.ExtensionsPageExtensionOutdatedFormatted(version: ExtensionService.CurrentVersion);
                var notificationSummary = FormatNotifications(notifications);
                Assert.HasCount(2, notifications, $"Actual notifications: [{notificationSummary}]");
                Assert.IsTrue(
                    notifications.All(n => n.Type == NotificationType.Error && n.Title == expectedOutdatedTitle),
                    $"Expected Error notifications titled '{expectedOutdatedTitle}', got [{notificationSummary}]");
                Assert.AreEqual(2, service.OutDateExtensionHostsCount);
                Assert.IsEmpty(service.HostModels);
                await DismissNotificationsAsync(window);

                var secondPage = new ExtensionsPage();
                host.Content = secondPage;
                await RenderAsync(window);
                notifications = host.Notifications.ToArray();
                Assert.HasCount(1, notifications, $"Actual notifications: [{FormatNotifications(notifications)}]");
                Assert.AreEqual(NotificationType.Warning, notifications[0].Type);
                Assert.AreEqual(
                    Strings.ExtensionsPageSomeExtensionsOutdatedFormatted(count: 2),
                    notifications[0].Title);
                await DismissNotificationsAsync(window);

                management = secondPage.FindControl<CommandBar>("ManagementCommandBar")!;
                var uninstallOutdatedButton = FindCommandBarButton(management,
                    Strings.ExtensionsPageUninstallOutdatedExtensionsButtonLabel());
                await ActivateCommandBarButtonAsync(window, management, uninstallOutdatedButton);
                notifications = host.Notifications.ToArray();
                Assert.HasCount(1, notifications, $"Actual notifications: [{FormatNotifications(notifications)}]");
                Assert.AreEqual(
                    Strings.ExtensionsPageMarkedOutdatedExtensionsPendingUninstallFormatted(count: 2),
                    notifications[0].Title);

                // Release COM wrapper finalizers before testing in-process startup deletion on Windows.
                for (var attempt = 0; attempt < 4; attempt++)
                {
                    GC.Collect();
                    GC.WaitForPendingFinalizers();
                    GC.Collect();
                }

                var reloadedSettings = AppInfo.LoadAppSettings(logger)!;
                using var restartedService = new ExtensionService(logger, reloadedSettings, loadInstalledHosts: true);
                Assert.IsFalse(File.Exists(Path.Combine(AppInfo.ExtensionsFolder, $"outdated-native{ext}")));
                Assert.IsFalse(Directory.Exists(Path.Combine(AppInfo.ExtensionsFolder, "outdated-native-dir")));
            }
            finally
            {
                service.ExpectedSdkVersion = ExtensionService.CurrentVersion;
                host.Shell.CloseAllPages();
                window.Close();
            }
        });
    }

    [TestMethod]
    public Task NearMaxPathWindowsDirectoryLoadsPinnedNativeFixtureViaZipAndDirectLoad()
    {
        var fixture = Environment.GetEnvironmentVariable("PIXEVAL_TEST_EXTENSION_FIXTURE");
        if (string.IsNullOrEmpty(fixture))
            Assert.Inconclusive("Set PIXEVAL_TEST_EXTENSION_FIXTURE to the pinned native fixture library.");
        Assert.IsTrue(File.Exists(fixture), $"Pinned native fixture library was not found: {fixture}");

        return UiTestSession.RunAsync(TestContext, async directory =>
        {
            var fixtureFileName = Path.GetFileName(fixture);
            var fixtureBytes = await File.ReadAllBytesAsync(fixture);
            var storage = new ExtensionStorageProvider();
            using var scope = AvaloniaLocator.EnterScope();
            AvaloniaLocator.CurrentMutable.Bind<IStorageProviderFactory>().ToConstant(storage);

            var service = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();

            var zipFolderBudget = 254 - (AppInfo.ExtensionsFolder.Length + 1 + fixtureFileName.Length + 1);
            var zipTopFolder = zipFolderBudget is >= 4 and <= 240
                ? zipFolderBudget >= 14
                    ? $"near-max-{new string('z', zipFolderBudget - 9)}"
                    : new string('z', zipFolderBudget)
                : "near-max-zip";
            var sourceDir = Path.Combine(directory, "sources");
            Directory.CreateDirectory(sourceDir);
            var zipSource = Path.Combine(sourceDir, "near-max-native.zip");
            CreateZip(zipSource, [($"{zipTopFolder}/{fixtureFileName}", fixtureBytes)]);

            var page = new ExtensionsPage();
            var host = new PageTestHost { Content = page };
            var window = new Window { Width = 1000, Height = 800, Content = host.Shell };
            string? nearMaxTempRoot = null;
            try
            {
                window.Show();
                await RenderAsync(window);

                var management = page.FindControl<CommandBar>("ManagementCommandBar")!;
                var addButton = page.FindControl<CommandBarButton>("AddExtensionsButton")!;
                await ActivateCommandBarButtonAsync(window, management, addButton);
                storage.Complete([new LocalStorageFile(zipSource)]);
                await UntilAsync(() => !page.IsInstallingExtensions);
                await RenderAsync(window);

                var notifications = host.Notifications.ToArray();
                var notificationSummary = FormatNotifications(notifications);
                Assert.HasCount(1, notifications, $"Actual notifications: [{notificationSummary}]");
                Assert.AreEqual(NotificationType.Success, notifications[0].Type, $"Unexpected notification: [{notificationSummary}]");
                Assert.AreEqual(Strings.ExtensionsPageExtensionLoadedSuccessfully(), notifications[0].Title);
                Assert.AreEqual("near-max-native.zip", notifications[0].Message);

                Assert.HasCount(1, service.HostModels);
                var zipHostModel = service.HostModels[0];
                Assert.AreEqual(zipTopFolder, zipHostModel.UninstallTargetRelativePath);
                Assert.IsFalse(
                    zipHostModel.HostLibraryPath.StartsWith(@"\\?\", StringComparison.Ordinal),
                    $"Persisted HostLibraryPath must remain unprefixed: {zipHostModel.HostLibraryPath}");
                if (OperatingSystem.IsWindows() && zipFolderBudget is >= 4 and <= 240)
                {
                    Assert.IsTrue(
                        zipHostModel.HostLibraryPath.Length is >= 250 and < 260,
                        $"Expected near-MAX_PATH zip target (< 260), actual {zipHostModel.HostLibraryPath.Length}: {zipHostModel.HostLibraryPath}");
                }

                nearMaxTempRoot = Path.Combine(Path.GetTempPath(), $"px-maxpath-{Guid.NewGuid():N}");
                var nearMaxDllPath = CreatePaddedExtensionCopy(
                    Path.Combine(nearMaxTempRoot, "near"),
                    targetDllPathLength: 254,
                    fixtureFileName,
                    fixtureBytes,
                    padChar: 'n');
                if (OperatingSystem.IsWindows() && Path.GetTempPath().Length + fixtureFileName.Length < 200)
                {
                    Assert.IsTrue(
                        nearMaxDllPath.Length is >= 250 and < 260,
                        $"Expected near-MAX_PATH direct path (< 260), actual {nearMaxDllPath.Length}: {nearMaxDllPath}");
                }

                VerifyDirectLoadAtPath(service, logger, nearMaxDllPath, ExtensionHostLoadResult.Loaded);

                service.ExpectedSdkVersion = "99.0.0";
                VerifyDirectLoadAtPath(service, logger, nearMaxDllPath, ExtensionHostLoadResult.OutdatedSdk);
                service.ExpectedSdkVersion = ExtensionService.CurrentVersion;

                var overMaxDllPath = CreatePaddedExtensionCopy(
                    Path.Combine(nearMaxTempRoot, "over"),
                    targetDllPathLength: 276,
                    fixtureFileName,
                    fixtureBytes,
                    padChar: 'o');
                Assert.IsTrue(overMaxDllPath.Length > 260, $"Expected > 260 chars, got {overMaxDllPath.Length}: {overMaxDllPath}");
                VerifyDirectLoadAtPath(service, logger, overMaxDllPath, ExtensionHostLoadResult.Loaded);
            }
            finally
            {
                service.ExpectedSdkVersion = ExtensionService.CurrentVersion;
                host.Content = null;
                host.Shell.CloseAllPages();
                window.Close();
                Dispatcher.UIThread.RunJobs();

                if (nearMaxTempRoot is not null && Directory.Exists(nearMaxTempRoot))
                {
                    for (var attempt = 0; attempt < 5; attempt++)
                    {
                        GC.Collect();
                        GC.WaitForPendingFinalizers();
                        GC.Collect();
                        try
                        {
                            Directory.Delete(nearMaxTempRoot, recursive: true);
                            break;
                        }
                        catch (Exception) when (attempt < 4)
                        {
                            await Task.Delay(50);
                        }
                    }
                }
            }
        });
    }

    private static string CreatePaddedExtensionCopy(
        string baseDirectory,
        int targetDllPathLength,
        string fileName,
        byte[] content,
        char padChar)
    {
        var currentDir = baseDirectory;
        var remaining = targetDllPathLength - (currentDir.Length + 1 + fileName.Length);
        while (remaining > 0)
        {
            var segmentLength = remaining switch
            {
                >= 64 => 60,
                >= 2 => remaining - 1,
                _ => 1
            };
            currentDir = Path.Combine(currentDir, new string(padChar, segmentLength));
            remaining = targetDllPathLength - (currentDir.Length + 1 + fileName.Length);
        }

        Directory.CreateDirectory(currentDir);
        var dllPath = Path.Combine(currentDir, fileName);
        File.WriteAllBytes(dllPath, content);
        return dllPath;
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void VerifyDirectLoadAtPath(
        ExtensionService service,
        FileLogger logger,
        string dllPath,
        ExtensionHostLoadResult expectedResult)
    {
        var result = service.TryLoadHostWithResult(dllPath, logger, out var model, out var outdatedVersion);
        Assert.AreEqual(expectedResult, result, $"Path ({dllPath.Length} chars): {dllPath}");
        if (expectedResult is ExtensionHostLoadResult.Loaded)
        {
            Assert.IsNotNull(model);
            Assert.AreEqual(Path.GetFullPath(dllPath), model.HostLibraryPath);
            Assert.IsFalse(model.HostLibraryPath.StartsWith(@"\\?\", StringComparison.Ordinal));
            service.UnloadHost(model);
        }
        else if (expectedResult is ExtensionHostLoadResult.OutdatedSdk)
        {
            Assert.IsNull(model);
            Assert.IsNotNull(outdatedVersion);
        }
    }

    private static string FormatNotifications(IEnumerable<INotification> notifications) =>
        string.Join("; ", notifications.Select(n => $"{n.Type}: {n.Title} | {n.Message}"));

    private static CommandBarButton FindCommandBarButton(CommandBar bar, string label) =>
        bar.PrimaryCommands.OfType<CommandBarButton>()
            .Concat(bar.SecondaryCommands.OfType<CommandBarButton>())
            .Single(button => button.Label == label);

    private static async Task ActivateCommandBarButtonAsync(Window window, CommandBar bar, CommandBarButton button)
    {
        bar.BringIntoView();
        await RenderAsync(window);
        if (button.IsInOverflow)
        {
            var more = bar.GetVisualDescendants().OfType<Button>().Single(control => control.Name is "PART_OverflowButton");
            Assert.IsTrue(more.Focus(), "Overflow button must accept focus.");
            Press(window, Key.Enter, PhysicalKey.Enter);
            await RenderAsync(window);
            Assert.IsTrue(bar.IsOpen, "Overflow menu must open when activated.");
        }

        await ActivateAsync(window, button);
        if (bar.IsOpen)
        {
            Press(window, Key.Escape, PhysicalKey.Escape);
            await RenderAsync(window);
        }
    }

    private static async Task ActivateViaInputAsync(
        Window window,
        LauncherWindowImpl impl,
        CommandBar bar,
        CommandBarButton button)
    {
        bar.BringIntoView();
        await RenderLauncherWindowAsync(window);
        if (button.IsInOverflow)
        {
            bar.IsOpen = true;
            await RenderLauncherWindowAsync(window);
        }

        var topLevel = TopLevel.GetTopLevel(button)!;
        var center = button.TranslatePoint(new Rect(button.Bounds.Size).Center, topLevel)!.Value;
        if (ReferenceEquals(topLevel, window))
            impl.ClickAt(center);
        else
        {
            topLevel.MouseMove(center);
            topLevel.MouseDown(center, MouseButton.Left);
            topLevel.MouseUp(center, MouseButton.Left);
        }

        await RenderLauncherWindowAsync(window);
    }

    private static async Task RenderLauncherWindowAsync(Window window)
    {
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        await Task.Delay(50);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
    }

    private static async Task DismissNotificationsAsync(Window window)
    {
        await RenderAsync(window);
        foreach (var card in window.GetVisualDescendants().OfType<NotificationCard>().ToArray())
        {
            if (!card.IsClosing)
            {
                var close = card.GetVisualDescendants().OfType<Button>().Single(button => button.Name == "PART_CloseButton");
                Assert.IsTrue(close.Focus(NavigationMethod.Tab));
                Press(window, Key.Space, PhysicalKey.Space);
            }

            await UntilAsync(() => !window.GetVisualDescendants().Contains(card));
        }
    }

    private static byte[] CreateHostMarkerBytes(string label)
    {
        var pe = new byte[1024];
        pe[0] = (byte) 'M';
        pe[1] = (byte) 'Z';
        BitConverter.GetBytes(0x40u).CopyTo(pe, 0x3C);

        pe[0x40] = (byte) 'P';
        pe[0x41] = (byte) 'E';
        BitConverter.GetBytes((ushort) 0x014C).CopyTo(pe, 0x44);
        BitConverter.GetBytes((ushort) 1).CopyTo(pe, 0x46);
        BitConverter.GetBytes((ushort) 0x00E0).CopyTo(pe, 0x54);
        BitConverter.GetBytes((ushort) 0x2000).CopyTo(pe, 0x56);

        BitConverter.GetBytes((ushort) 0x010B).CopyTo(pe, 0x58);
        BitConverter.GetBytes(0x1000u).CopyTo(pe, 0x78);
        BitConverter.GetBytes(0x0200u).CopyTo(pe, 0x7C);
        BitConverter.GetBytes(0x2000u).CopyTo(pe, 0x90);
        BitConverter.GetBytes(0x0200u).CopyTo(pe, 0x94);
        BitConverter.GetBytes(16u).CopyTo(pe, 0xB4);
        BitConverter.GetBytes(0x1000u).CopyTo(pe, 0xB8);
        BitConverter.GetBytes(0x0100u).CopyTo(pe, 0xBC);

        Encoding.ASCII.GetBytes(".edata\0\0").CopyTo(pe, 0x138);
        BitConverter.GetBytes(0x0100u).CopyTo(pe, 0x140);
        BitConverter.GetBytes(0x1000u).CopyTo(pe, 0x144);
        BitConverter.GetBytes(0x0200u).CopyTo(pe, 0x148);
        BitConverter.GetBytes(0x0200u).CopyTo(pe, 0x14C);
        BitConverter.GetBytes(0x40000040u).CopyTo(pe, 0x15C);

        BitConverter.GetBytes(1u).CopyTo(pe, 0x210);
        BitConverter.GetBytes(1u).CopyTo(pe, 0x214);
        BitConverter.GetBytes(1u).CopyTo(pe, 0x218);
        BitConverter.GetBytes(0x1028u).CopyTo(pe, 0x21C);
        BitConverter.GetBytes(0x102Cu).CopyTo(pe, 0x220);
        BitConverter.GetBytes(0x1030u).CopyTo(pe, 0x224);
        BitConverter.GetBytes(0x1100u).CopyTo(pe, 0x228);
        BitConverter.GetBytes(0x1034u).CopyTo(pe, 0x22C);
        BitConverter.GetBytes((ushort) 0).CopyTo(pe, 0x230);
        Encoding.ASCII.GetBytes("GetExtensionsHost\0").CopyTo(pe, 0x234);

        var labelBytes = Encoding.UTF8.GetBytes(label);
        labelBytes.AsSpan(0, Math.Min(labelBytes.Length, pe.Length - 0x260)).CopyTo(pe.AsSpan(0x260));
        return pe;
    }

    private static void CreateZip(string path, IReadOnlyList<(string EntryName, byte[] Content)> entries)
    {
        using var stream = File.Create(path);
        using var archive = new ZipArchive(stream, ZipArchiveMode.Create);
        foreach (var (entryName, content) in entries)
        {
            var entry = archive.CreateEntry(entryName);
            using var entryStream = entry.Open();
            entryStream.Write(content);
        }
    }

    private static void CreateMidExtractionCorruptZip(string path, string ext)
    {
        const string marker = "CORRUPT_PAYLOAD_MARKER_BYTES_0123456789";
        byte[] zipBytes;
        using (var memory = new MemoryStream())
        {
            using (var archive = new ZipArchive(memory, ZipArchiveMode.Create, leaveOpen: true))
            {
                var hostEntry = archive.CreateEntry($"partial/host{ext}", CompressionLevel.NoCompression);
                using (var hostStream = hostEntry.Open())
                    hostStream.Write(CreateHostMarkerBytes("partial"));

                var payloadEntry = archive.CreateEntry("partial/payload.bin", CompressionLevel.NoCompression);
                using (var payloadStream = payloadEntry.Open())
                    payloadStream.Write(Encoding.ASCII.GetBytes(marker));
            }

            zipBytes = memory.ToArray();
        }

        var markerBytes = Encoding.ASCII.GetBytes(marker);
        var offset = zipBytes.AsSpan().IndexOf(markerBytes);
        Assert.IsGreaterThanOrEqualTo(0, offset, "Stored zip payload marker must exist for corruption test.");
        zipBytes[offset] = (byte) 'X';
        File.WriteAllBytes(path, zipBytes);
    }

    private sealed class ExtensionStorageProvider : IStorageProvider, IStorageProviderFactory
    {
        private TaskCompletionSource<IReadOnlyList<IStorageFile>>? _pending;

        internal int Calls { get; private set; }
        internal bool HasPending => _pending is not null;
        internal FilePickerOpenOptions? Options { get; private set; }

        public bool CanOpen => true;
        public bool CanSave => false;
        public bool CanPickFolder => false;

        public IStorageProvider CreateProvider(TopLevel topLevel) => this;

        public Task<IReadOnlyList<IStorageFile>> OpenFilePickerAsync(FilePickerOpenOptions options)
        {
            if (_pending is not null)
                throw new InvalidOperationException("A file picker request is already pending.");
            Calls++;
            Options = options;
            _pending = new(TaskCreationOptions.RunContinuationsAsynchronously);
            return _pending.Task;
        }

        internal TaskCompletionSource<IReadOnlyList<IStorageFile>> TakePending()
        {
            var pending = _pending ?? throw new InvalidOperationException("No pending file picker request.");
            _pending = null;
            return pending;
        }

        internal void Complete(IReadOnlyList<IStorageFile> files) => TakePending().SetResult(files);

        public async Task<OpenFilePickerResult> OpenFilePickerWithResultAsync(FilePickerOpenOptions options) =>
            new() { Files = await OpenFilePickerAsync(options) };

        public Task<IStorageFile?> SaveFilePickerAsync(FilePickerSaveOptions options) => throw new NotSupportedException();
        public Task<SaveFilePickerResult> SaveFilePickerWithResultAsync(FilePickerSaveOptions options) => throw new NotSupportedException();
        public Task<IReadOnlyList<IStorageFolder>> OpenFolderPickerAsync(FolderPickerOpenOptions options) => throw new NotSupportedException();
        public Task<IStorageBookmarkFile?> OpenFileBookmarkAsync(string bookmark) => throw new NotSupportedException();
        public Task<IStorageBookmarkFolder?> OpenFolderBookmarkAsync(string bookmark) => throw new NotSupportedException();
        public Task<IStorageFile?> TryGetFileFromPathAsync(Uri filePath) => throw new NotSupportedException();
        public Task<IStorageFolder?> TryGetFolderFromPathAsync(Uri folderPath) => throw new NotSupportedException();
        public Task<IStorageFolder?> TryGetWellKnownFolderAsync(WellKnownFolder wellKnownFolder) => throw new NotSupportedException();
    }

    private sealed class LocalStorageFile(string fullPath) : IStorageFile
    {
        internal bool Disposed { get; private set; }
        public string Name => System.IO.Path.GetFileName(fullPath);
        public Uri Path { get; } = new(fullPath);
        public bool CanBookmark => false;

        public void Dispose() => Disposed = true;
        public Task<StorageItemProperties> GetBasicPropertiesAsync() => throw new NotSupportedException();
        public Task<string?> SaveBookmarkAsync() => throw new NotSupportedException();
        public Task<IStorageFolder?> GetParentAsync() => throw new NotSupportedException();
        public Task DeleteAsync() => throw new NotSupportedException();
        public Task<IStorageItem?> MoveAsync(IStorageFolder destination) => throw new NotSupportedException();
        public Task<Stream> OpenReadAsync() => throw new NotSupportedException();
        public Task<Stream> OpenWriteAsync() => throw new NotSupportedException();
    }

    private sealed class NonLocalStorageFile(string name, Uri path) : IStorageFile
    {
        internal bool Disposed { get; private set; }
        public string Name => name;
        public Uri Path => path;
        public bool CanBookmark => false;

        public void Dispose() => Disposed = true;
        public Task<StorageItemProperties> GetBasicPropertiesAsync() => throw new NotSupportedException();
        public Task<string?> SaveBookmarkAsync() => throw new NotSupportedException();
        public Task<IStorageFolder?> GetParentAsync() => throw new NotSupportedException();
        public Task DeleteAsync() => throw new NotSupportedException();
        public Task<IStorageItem?> MoveAsync(IStorageFolder destination) => throw new NotSupportedException();
        public Task<Stream> OpenReadAsync() => throw new NotSupportedException();
        public Task<Stream> OpenWriteAsync() => throw new NotSupportedException();
    }

    private sealed class TestLauncher : ILauncher
    {
        internal List<Uri> LaunchedUris { get; } = [];
        internal List<IStorageItem> LaunchedFiles { get; } = [];

        public Task<bool> LaunchUriAsync(Uri uri)
        {
            LaunchedUris.Add(uri);
            return Task.FromResult(true);
        }

        public Task<bool> LaunchFileAsync(IStorageItem storageItem)
        {
            LaunchedFiles.Add(storageItem);
            return Task.FromResult(true);
        }
    }

    private sealed class LauncherWindowImpl(IWindowImpl inner, ILauncher launcher) : IWindowImpl
    {
        private readonly MouseDevice _mouseDevice = new(new Pointer(Pointer.GetNextFreeId(), PointerType.Mouse, true));
        private IInputRoot? _inputRoot;
        private ulong _timestamp = 1;

        internal void ClickAt(Point point)
        {
            var root = _inputRoot ?? throw new InvalidOperationException("Input root is not initialized.");
            Input?.Invoke(new RawPointerEventArgs(_mouseDevice, _timestamp++, root, RawPointerEventType.Move, point, RawInputModifiers.None));
            Input?.Invoke(new RawPointerEventArgs(_mouseDevice, _timestamp++, root, RawPointerEventType.LeftButtonDown, point, RawInputModifiers.None));
            Input?.Invoke(new RawPointerEventArgs(_mouseDevice, _timestamp++, root, RawPointerEventType.LeftButtonUp, point, RawInputModifiers.None));
        }

        public object? TryGetFeature(Type featureType) =>
            featureType == typeof(ILauncher) ? launcher : inner.TryGetFeature(featureType);

        public WindowState WindowState { get => inner.WindowState; set => inner.WindowState = value; }
        public bool WindowStateGetterIsUsable => inner.WindowStateGetterIsUsable;
        public Action<WindowState>? WindowStateChanged { get => inner.WindowStateChanged; set => inner.WindowStateChanged = value; }
        public Action? GotInputWhenDisabled { get => inner.GotInputWhenDisabled; set => inner.GotInputWhenDisabled = value; }
        public Func<WindowCloseReason, bool>? Closing { get => inner.Closing; set => inner.Closing = value; }
        public bool IsClientAreaExtendedToDecorations => inner.IsClientAreaExtendedToDecorations;
        public Action<bool>? ExtendClientAreaToDecorationsChanged { get => inner.ExtendClientAreaToDecorationsChanged; set => inner.ExtendClientAreaToDecorationsChanged = value; }
        public bool NeedsManagedDecorations => inner.NeedsManagedDecorations;
        public PlatformRequestedDrawnDecoration RequestedDrawnDecorations => inner.RequestedDrawnDecorations;
        public Action? DrawnDecorationsRequestChanged { get => inner.DrawnDecorationsRequestChanged; set => inner.DrawnDecorationsRequestChanged = value; }
        public Thickness ExtendedMargins => inner.ExtendedMargins;
        public Thickness OffScreenMargin => inner.OffScreenMargin;
        public PlatformAllowedWindowActions AllowedWindowActions => inner.AllowedWindowActions;
        public Action<PlatformAllowedWindowActions>? AllowedWindowActionsChanged { get => inner.AllowedWindowActionsChanged; set => inner.AllowedWindowActionsChanged = value; }
        public Size? FrameSize => inner.FrameSize;
        public PixelPoint Position => inner.Position;
        public Action<PixelPoint>? PositionChanged { get => inner.PositionChanged; set => inner.PositionChanged = value; }
        public Action? Deactivated { get => inner.Deactivated; set => inner.Deactivated = value; }
        public Action? Activated { get => inner.Activated; set => inner.Activated = value; }
        public Size MaxAutoSizeHint => inner.MaxAutoSizeHint;
        public double DesktopScaling => inner.DesktopScaling;
        public IPlatformHandle? Handle => inner.Handle;
        public Size ClientSize => inner.ClientSize;
        public double RenderScaling => inner.RenderScaling;
        public IPlatformRenderSurface[] Surfaces => inner.Surfaces;
        public Action<RawInputEventArgs>? Input { get => inner.Input; set => inner.Input = value; }
        public Action<Rect>? Paint { get => inner.Paint; set => inner.Paint = value; }
        public Action<Size, WindowResizeReason>? Resized { get => inner.Resized; set => inner.Resized = value; }
        public Action<double>? ScalingChanged { get => inner.ScalingChanged; set => inner.ScalingChanged = value; }
        public Action<WindowTransparencyLevel>? TransparencyLevelChanged { get => inner.TransparencyLevelChanged; set => inner.TransparencyLevelChanged = value; }
        public object? PlatformSpecificSceneInfo => inner.PlatformSpecificSceneInfo;
        public Action<object?>? PlatformSpecificSceneInfoChanged { get => inner.PlatformSpecificSceneInfoChanged; set => inner.PlatformSpecificSceneInfoChanged = value; }
        public Compositor Compositor => inner.Compositor;
        public Action? Closed { get => inner.Closed; set => inner.Closed = value; }
        public Action? LostFocus { get => inner.LostFocus; set => inner.LostFocus = value; }
        public WindowTransparencyLevel TransparencyLevel => inner.TransparencyLevel;
        public AcrylicPlatformCompensationLevels AcrylicCompensationLevels => inner.AcrylicCompensationLevels;

        public void SetTitle(string? title) => inner.SetTitle(title);
        public void SetParent(IWindowImpl? parent) => inner.SetParent(parent);
        public void SetEnabled(bool enable) => inner.SetEnabled(enable);
        public void SetWindowDecorations(WindowDecorations enabled) => inner.SetWindowDecorations(enabled);
        public void SetIcon(IWindowIconImpl? icon) => inner.SetIcon(icon);
        public void ShowTaskbarIcon(bool value) => inner.ShowTaskbarIcon(value);
        public void CanResize(bool value) => inner.CanResize(value);
        public void SetCanMinimize(bool value) => inner.SetCanMinimize(value);
        public void SetCanMaximize(bool value) => inner.SetCanMaximize(value);
        public void BeginMoveDrag(PointerPressedEventArgs e) => inner.BeginMoveDrag(e);
        public void BeginResizeDrag(WindowEdge edge, PointerPressedEventArgs e) => inner.BeginResizeDrag(edge, e);
        public void Resize(Size clientSize, WindowResizeReason reason = WindowResizeReason.Application) => inner.Resize(clientSize, reason);
        public void Move(PixelPoint point) => inner.Move(point);
        public void SetMinMaxSize(Size minSize, Size maxSize) => inner.SetMinMaxSize(minSize, maxSize);
        public void SetExtendClientAreaToDecorationsHint(bool extendIntoClientAreaHint) => inner.SetExtendClientAreaToDecorationsHint(extendIntoClientAreaHint);
        public void SetExtendClientAreaTitleBarHeightHint(double titleBarHeight) => inner.SetExtendClientAreaTitleBarHeightHint(titleBarHeight);
        public void SetShadowExtents(Thickness extents) => inner.SetShadowExtents(extents);
        public void Show(bool activate, bool isDialog) => inner.Show(activate, isDialog);
        public void Hide() => inner.Hide();
        public void Activate() => inner.Activate();
        public void SetTopmost(bool value) => inner.SetTopmost(value);
        public void SetInputRoot(IInputRoot inputRoot)
        {
            _inputRoot = inputRoot;
            inner.SetInputRoot(inputRoot);
        }
        public Point PointToClient(PixelPoint point) => inner.PointToClient(point);
        public PixelPoint PointToScreen(Point point) => inner.PointToScreen(point);
        public void SetCursor(ICursorImpl? cursor) => inner.SetCursor(cursor);
        public IPopupImpl? CreatePopup() => inner.CreatePopup();
        public void SetTransparencyLevelHint(IReadOnlyList<WindowTransparencyLevel> transparencyLevels) => inner.SetTransparencyLevelHint(transparencyLevels);
        public void SetFrameThemeVariant(PlatformThemeVariant? themeVariant) => inner.SetFrameThemeVariant(themeVariant);
        public void Dispose() => inner.Dispose();
    }

    private sealed class ManagedFixtureHost(string sdkVersion, string helpLink) : IExtensionsHost
    {
        public string GetExtensionName() => "Lifecycle Fixture Host";
        public string GetAuthorName() => "Pixeval Tests";
        public string GetExtensionLink() => "https://example.invalid/ext";
        public string GetHelpLink() => helpLink;
        public string GetDescription() => "Controlled host for extension lifecycle verification.";
        public string GetSdkVersion() => sdkVersion;
        public string GetVersion() => "1.0.0";
        public IExtension[] GetExtensions(out int returnCount) { returnCount = 0; return []; }
        public byte[]? GetIcon(out int returnCount) { returnCount = 0; return null; }
        public void Initialize(string cultureName, string tempDirectory, string extensionDirectory, ILogger logger) { }
    }
}
