// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Pixeval.Localization;
using Pixeval.Plugin;
using Pixeval.Services.Background;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Views.Settings;

public partial class ExtensionsPage : IconContentPage
{
    public static readonly DirectProperty<ExtensionsPage, ObservableCollection<ExtensionsHostModel>> ModelsProperty =
        AvaloniaProperty.RegisterDirect<ExtensionsPage, ObservableCollection<ExtensionsHostModel>>(nameof(Models), page => page.Models);

    public static readonly DirectProperty<ExtensionsPage, bool> IsInstallingExtensionsProperty =
        AvaloniaProperty.RegisterDirect<ExtensionsPage, bool>(nameof(IsInstallingExtensions), static page => page.IsInstallingExtensions);

    private ExtensionService ExtensionService => this.GetRequiredUiService<ExtensionService>();

    private bool _firstTime = true;
    private CancellationTokenSource? _lifetimeCancellationTokenSource;
    private object? _activeInstallOperation;

    public bool IsInstallingExtensions
    {
        get;
        private set => SetAndRaise(IsInstallingExtensionsProperty, ref field, value);
    }

    public ObservableCollection<ExtensionsHostModel> Models
    {
        get;
        private set => SetAndRaise(ModelsProperty, ref field, value);
    } = [];

    public ExtensionsPage()
    {
        InitializeComponent();
        AddHandler(ViewModelDisposal.RequestDisposeEvent, OnRequestDispose);
    }

    /// <inheritdoc />
    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        CancelLifetime();
        _lifetimeCancellationTokenSource = new();
        Models = ExtensionService.HostModels;
        if (_firstTime && ExtensionService.OutDateExtensionHostsCount is var count and not 0)
        {
            _firstTime = false;
            this.Notifications.ShowWarning(
                Strings.ExtensionsPageSomeExtensionsOutdatedFormatted(count: count));
        }
    }

    /// <inheritdoc />
    protected override void OnUnloaded(RoutedEventArgs e)
    {
        CancelLifetime();
        base.OnUnloaded(e);
    }

    /// <inheritdoc />
    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        CancelLifetime();
        base.OnDetachedFromVisualTree(e);
    }

    private void OnRequestDispose(object? sender, RoutedEventArgs e) => CancelLifetime();

    private void CancelLifetime()
    {
        _activeInstallOperation = null;
        IsInstallingExtensions = false;
        var source = _lifetimeCancellationTokenSource;
        _lifetimeCancellationTokenSource = null;
        if (source is null)
            return;
        source.Cancel();
        source.Dispose();
    }

    private bool IsCurrentInstall(object operation, CancellationToken token) =>
        !token.IsCancellationRequested
        && ReferenceEquals(_activeInstallOperation, operation)
        && IsLoaded
        && TopLevel.GetTopLevel(this) is not null;

    private void AddExtensionsOnClick(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => AddExtensionsOnClickAsync(sender, e));

    private async Task AddExtensionsOnClickAsync(object? sender, RoutedEventArgs e)
    {
        if (IsInstallingExtensions
            || !IsLoaded
            || _lifetimeCancellationTokenSource is not { } cts)
            return;

        if (ExtensionService.NativeLibraryExtension is not { } extension)
        {
            this.Notifications.ShowError(Strings.ExtensionsPagePlatformNotSupportExtensions());
            return;
        }

        var token = cts.Token;
        if (token.IsCancellationRequested)
            return;

        var operation = new object();
        _activeInstallOperation = operation;
        IsInstallingExtensions = true;
        var logger = this.GetRequiredUiService<FileLogger>();
        IReadOnlyList<IStorageFile>? files = null;
        try
        {
            files = await this.StoragePicker.OpenFilesAsync(new()
            {
                FileTypeFilter =
                [
                    new("Zipped Extension") { Patterns = ["*.zip"] },
                    new("Native Library Extension") { Patterns = ["*" + extension] }
                ],
                AllowMultiple = true
            });

            if (!IsCurrentInstall(operation, token))
                return;

            foreach (var file in files)
            {
                if (!IsCurrentInstall(operation, token))
                    return;

                var localPath = file.TryGetLocalPath();
                var fileName = !string.IsNullOrWhiteSpace(file.Name)
                    ? file.Name
                    : Path.GetFileName(localPath) ?? "";
                if (string.IsNullOrWhiteSpace(localPath) || !File.Exists(localPath))
                {
                    this.Notifications.ShowError(
                        Strings.ExtensionsPageExtensionLoadFailed(),
                        fileName);
                    continue;
                }

                var fileInfo = new FileInfo(localPath);
                if (string.IsNullOrWhiteSpace(fileName))
                    fileName = fileInfo.Name;

                var fileExtension = fileInfo.Extension.ToLowerInvariant();
                if (fileExtension != ".zip" && fileExtension != extension)
                {
                    this.Notifications.ShowError(
                        Strings.ExtensionsPageExtensionLoadFailed(),
                        fileName);
                    continue;
                }

                if (fileExtension == extension
                    && Path.Exists(Path.Combine(AppInfo.ExtensionsFolder, fileInfo.Name)))
                {
                    this.Notifications.ShowError(
                        Strings.ExtensionsPageExtensionFileExistedError(),
                        fileName);
                    continue;
                }

                var pluginEngine = ExtensionService.PluginEngine;
                try
                {
                    var installResult = await Task.Run(() =>
                    {
                        token.ThrowIfCancellationRequested();
                        return pluginEngine.VerifyAndInstallPlugin(fileInfo.FullName, AppInfo.ExtensionsFolder);
                    }, token);

                    if (!IsCurrentInstall(operation, token))
                        return;

                    if (installResult.InstalledHostLibraries.Count is 0)
                    {
                        this.Notifications.ShowWarning(
                            Strings.ExtensionsPageZipContainsNoExtension(), fileName);
                        continue;
                    }

                    foreach (var libraryPath in installResult.InstalledHostLibraries)
                    {
                        if (!IsCurrentInstall(operation, token))
                            return;
                        LoadExtension(libraryPath, fileName);
                    }
                }
                catch (OperationCanceledException) when (token.IsCancellationRequested)
                {
                    throw;
                }
                catch (PluginError.AlreadyExists)
                {
                    if (!IsCurrentInstall(operation, token))
                        return;
                    this.Notifications.ShowError(
                        Strings.ExtensionsPageExtensionFileExistedError(),
                        fileName);
                }
                catch (PluginError.MissingEntryPoint)
                {
                    if (!IsCurrentInstall(operation, token))
                        return;
                    this.Notifications.ShowError(
                        Strings.ExtensionsPageExtensionLoadFailed(),
                        fileName);
                }
                catch (Exception ex)
                {
                    if (!IsCurrentInstall(operation, token))
                        return;
                    this.Notifications.ShowError(Strings.ExtensionsPageExtensionLoadFailed(),
                        $"{fileName}: {ex.Message}");
                }
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception ex)
        {
            if (IsCurrentInstall(operation, token))
                this.Notifications.ShowError(Strings.ExtensionsPageExtensionLoadFailed(), ex.Message);
        }
        finally
        {
            if (files is not null)
                foreach (var file in files)
                    file.Dispose();

            if (ReferenceEquals(_activeInstallOperation, operation))
            {
                _activeInstallOperation = null;
                IsInstallingExtensions = false;
            }
        }

        return;

        void LoadExtension(string libraryPath, string fileName)
        {
            if (!IsCurrentInstall(operation, token))
                return;

            try
            {
                var result =
                    ExtensionService.TryLoadHostWithResult(libraryPath, logger, out _, out var outdatedVersion);
                if (!IsCurrentInstall(operation, token))
                    return;

                if (result is ExtensionHostLoadResult.Loaded)
                {
                    this.Notifications.ShowSuccess(
                        Strings.ExtensionsPageExtensionLoadedSuccessfully(), fileName);
                    return;
                }

                this.Notifications.ShowError(
                    outdatedVersion is null
                        ? Strings.ExtensionsPageExtensionLoadFailed()
                        : Strings.ExtensionsPageExtensionOutdatedFormatted(version: outdatedVersion),
                    fileName);
            }
            catch (Exception ex)
            {
                if (IsCurrentInstall(operation, token))
                    this.Notifications.ShowError(Strings.ExtensionsPageExtensionLoadFailed(),
                        $"{fileName}: {ex.Message}");
            }
        }
    }

    private void UninstallHostOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;

        if (model.IsPendingUninstall)
        {
            if (ExtensionService.CancelHostUninstall(model))
                this.Notifications.ShowInformation(
                    Strings.ExtensionsPageExtensionPendingUninstallCancelled(),
                    model.Name);
            return;
        }

        if (ExtensionService.ScheduleHostUninstall(model))
            this.Notifications.ShowInformation(
                Strings.ExtensionsPageExtensionWillUninstallOnNextStartup(),
                model.Name);
    }

    private void UninstallAllExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        var count = ExtensionService.ScheduleAllHostUninstalls();
        this.Notifications.ShowInformation(count is 0
            ? Strings.ExtensionsPageNoExtensionsToUninstall()
            : Strings.ExtensionsPageMarkedExtensionsPendingUninstallFormatted(count: count));
    }

    private void UninstallOutdatedExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        var count = ExtensionService.ScheduleOutdatedHostUninstalls();
        this.Notifications.ShowInformation(count is 0
            ? Strings.ExtensionsPageNoOutdatedExtensionsToUninstall()
            : Strings.ExtensionsPageMarkedOutdatedExtensionsPendingUninstallFormatted(count: count));
    }

    private void OpenExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        _ = this.LauncherService.LaunchDirectoryInfoAsync(new DirectoryInfo(AppInfo.ExtensionsFolder));
    }

    private void ExtensionsHelpOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is Control { Tag: Uri uri })
            _ = this.LauncherService.LaunchUriAsync(uri);
    }

    private void ExtensionsPriorityUpOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;
        var oldIndex = Models.IndexOf(model);
        if (oldIndex < 1)
            return;

        Models.Move(oldIndex, oldIndex - 1);
    }

    private void ExtensionsPriorityDownOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;
        var oldIndex = Models.IndexOf(model);
        if (oldIndex < 0 || oldIndex >= Models.Count - 1)
            return;

        Models.Move(oldIndex, oldIndex + 1);
    }

    private void ExtensionsPriorityTopOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;
        var oldIndex = Models.IndexOf(model);
        if (oldIndex < 1)
            return;

        Models.Move(oldIndex, 0);
    }

    private void ExtensionsPriorityBottomOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;
        var oldIndex = Models.IndexOf(model);
        if (oldIndex < 0 || oldIndex >= Models.Count - 1)
            return;

        Models.Move(oldIndex, Models.Count - 1);
    }
}
