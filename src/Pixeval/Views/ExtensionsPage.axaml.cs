// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.AppManagement;
using Pixeval.I18N;
using Pixeval.Models.Extensions;
using Pixeval.Utilities;

namespace Pixeval.Views;

public partial class ExtensionsPage : IconContentPage
{
    public static readonly DirectProperty<ExtensionsPage, bool> IsInstallingExtensionsProperty =
        AvaloniaProperty.RegisterDirect<ExtensionsPage, bool>(
            nameof(IsInstallingExtensions),
            static page => page.IsInstallingExtensions);

    private ExtensionService ExtensionService { get; } =
        App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();

    private bool _firstTime = true;
    private CancellationTokenSource? _lifetimeCancellationTokenSource;
    private object? _activeInstallOperation;

    public bool IsInstallingExtensions
    {
        get;
        private set => SetAndRaise(IsInstallingExtensionsProperty, ref field, value);
    }

    public ObservableCollection<ExtensionsHostModel> Models => ExtensionService.HostModels;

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
        if (_firstTime && ExtensionService.OutDateExtensionHostsCount is var count and not 0)
        {
            _firstTime = false;
            TopLevel.GetTopLevel(this)?.ViewContainer?.ShowWarning(
                I18NManager.GetResource(ExtensionsPageResources.SomeExtensionsOutdatedFormatted, count));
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
        && TopLevel.GetTopLevel(this)?.ViewContainer is not null;

    private async void AddExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        if (IsInstallingExtensions
            || !IsLoaded
            || _lifetimeCancellationTokenSource is not { } cts
            || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer, StorageProvider: { } provider })
            return;

        if (ExtensionService.NativeLibraryExtension is not { } extension)
        {
            viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.PlatformNotSupportExtensions));
            return;
        }

        var token = cts.Token;
        if (token.IsCancellationRequested)
            return;

        var operation = new object();
        _activeInstallOperation = operation;
        IsInstallingExtensions = true;
        var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
        IReadOnlyList<IStorageFile>? files = null;
        try
        {
            files = await provider.OpenFilePickerAsync(new()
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
                    viewContainer.ShowError(
                        I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                        fileName);
                    continue;
                }

                var fileInfo = new FileInfo(localPath);
                if (string.IsNullOrWhiteSpace(fileName))
                    fileName = fileInfo.Name;

                switch (fileInfo.Extension.ToLowerInvariant())
                {
                    case { } ext when ext == extension:
                    {
                        var newLibraryPath = Path.Combine(AppInfo.ExtensionsFolder, fileInfo.Name);
                        if (Path.Exists(newLibraryPath))
                        {
                            viewContainer.ShowError(
                                I18NManager.GetResource(ExtensionsPageResources.ExtensionFileExistedError), fileName);
                            continue;
                        }

                        try
                        {
                            _ = fileInfo.CopyTo(newLibraryPath);
                        }
                        catch (Exception ex)
                        {
                            viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                                $"{fileName}: {ex.Message}");
                            continue;
                        }

                        LoadExtension(newLibraryPath, fileName);
                        break;
                    }
                    case ".zip":
                        await InstallZipExtensionAsync(fileInfo, fileName);
                        break;
                    default:
                        viewContainer.ShowError(
                            I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                            fileName);
                        break;
                }
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception ex)
        {
            if (IsCurrentInstall(operation, token))
                viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed), ex.Message);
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

        async Task InstallZipExtensionAsync(FileInfo fileInfo, string fileName)
        {
            try
            {
                var (destinationDirectory, hostLibraryEntryNames) = await Task.Run(() =>
                {
                    token.ThrowIfCancellationRequested();
                    using var zipArchive = ZipFile.OpenRead(fileInfo.FullName);
                    return ExtensionService.CreateExtensionZipExtractionPlan(
                        zipArchive,
                        fileInfo.FullName,
                        AppInfo.ExtensionsFolder);
                }, token);

                if (!IsCurrentInstall(operation, token))
                    return;

                if (hostLibraryEntryNames.Count is 0)
                {
                    viewContainer.ShowWarning(
                        I18NManager.GetResource(ExtensionsPageResources.ZipContainsNoExtension), fileName);
                    return;
                }

                if (!TryGetExtractionTargetDirectory(
                        AppInfo.ExtensionsFolder,
                        destinationDirectory,
                        hostLibraryEntryNames[0],
                        out var targetDirectory))
                {
                    viewContainer.ShowError(
                        I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed), fileName);
                    return;
                }

                var plannedLibraryPaths = hostLibraryEntryNames
                    .Select(libraryName => Path.Combine(destinationDirectory, libraryName))
                    .ToArray();
                if (Path.Exists(targetDirectory) || plannedLibraryPaths.Any(Path.Exists))
                {
                    viewContainer.ShowError(
                        I18NManager.GetResource(ExtensionsPageResources.ExtensionFileExistedError), fileName);
                    return;
                }

                var targetCreated = false;
                try
                {
                    targetCreated = !Path.Exists(targetDirectory);
                    await Task.Run(() =>
                    {
                        token.ThrowIfCancellationRequested();
                        ZipFile.ExtractToDirectory(fileInfo.FullName, destinationDirectory);
                    }, token);
                }
                catch (OperationCanceledException) when (token.IsCancellationRequested)
                {
                    if (targetCreated)
                        CleanupPartialDirectory(targetDirectory);
                    throw;
                }
                catch (Exception ex)
                {
                    if (targetCreated)
                        CleanupPartialDirectory(targetDirectory);
                    if (!IsCurrentInstall(operation, token))
                        return;
                    viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                        $"{fileName}: {ex.Message}");
                    return;
                }

                if (!IsCurrentInstall(operation, token))
                {
                    if (targetCreated)
                        CleanupPartialDirectory(targetDirectory);
                    return;
                }

                foreach (var libraryName in hostLibraryEntryNames)
                {
                    if (!IsCurrentInstall(operation, token))
                        return;
                    var newLibraryPath = Path.Combine(destinationDirectory, libraryName);
                    LoadExtension(newLibraryPath, fileName);
                }
            }
            catch (OperationCanceledException) when (token.IsCancellationRequested)
            {
                throw;
            }
            catch (Exception ex)
            {
                if (IsCurrentInstall(operation, token))
                    viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                        $"{fileName}: {ex.Message}");
            }
        }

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
                    viewContainer.ShowSuccess(
                        I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadedSuccessfully), fileName);
                    return;
                }

                viewContainer.ShowError(
                    outdatedVersion is null
                        ? I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed)
                        : I18NManager.GetResource(ExtensionsPageResources.ExtensionOutdatedFormatted, outdatedVersion),
                    fileName);
            }
            catch (Exception ex)
            {
                if (IsCurrentInstall(operation, token))
                    viewContainer.ShowError(I18NManager.GetResource(ExtensionsPageResources.ExtensionLoadFailed),
                        $"{fileName}: {ex.Message}");
            }
        }
    }

    private static bool TryGetExtractionTargetDirectory(
        string extensionsFolder,
        string destinationDirectory,
        string firstHostEntryName,
        out string targetDirectory)
    {
        var extensionsRoot = Path.TrimEndingDirectorySeparator(Path.GetFullPath(extensionsFolder));
        var destinationFullPath = Path.TrimEndingDirectorySeparator(Path.GetFullPath(destinationDirectory));
        var pathComparison = OperatingSystem.IsWindows()
            ? StringComparison.OrdinalIgnoreCase
            : StringComparison.Ordinal;

        targetDirectory = string.Equals(destinationFullPath, extensionsRoot, pathComparison)
            && Path.GetDirectoryName(firstHostEntryName) is { Length: > 0 } topLevelDirectory
            ? Path.Combine(destinationFullPath, topLevelDirectory)
            : destinationFullPath;

        return IsStrictChildDirectory(extensionsRoot, targetDirectory);
    }

    private static void CleanupPartialDirectory(string targetDirectory)
    {
        if (IsStrictChildDirectory(AppInfo.ExtensionsFolder, targetDirectory))
            _ = FileHelper.TryDeleteDirectory(targetDirectory);
    }

    private static bool IsStrictChildDirectory(string rootDirectory, string candidateDirectory)
    {
        var fullRoot = Path.TrimEndingDirectorySeparator(Path.GetFullPath(rootDirectory));
        var fullCandidate = Path.TrimEndingDirectorySeparator(Path.GetFullPath(candidateDirectory));
        var relative = Path.GetRelativePath(fullRoot, fullCandidate);
        return relative is not "" and not "."
            && !Path.IsPathRooted(relative)
            && !relative.Equals("..", StringComparison.Ordinal)
            && !relative.StartsWith($"..{Path.DirectorySeparatorChar}", StringComparison.Ordinal)
            && !relative.StartsWith($"..{Path.AltDirectorySeparatorChar}", StringComparison.Ordinal);
    }

    private void UninstallHostOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: ExtensionsHostModel model })
            return;

        var viewContainer = TopLevel.GetTopLevel(this)?.ViewContainer;
        if (model.IsPendingUninstall)
        {
            if (ExtensionService.CancelHostUninstall(model))
                viewContainer?.ShowInformation(
                    I18NManager.GetResource(ExtensionsPageResources.ExtensionPendingUninstallCancelled),
                    model.Name);
            return;
        }

        if (ExtensionService.ScheduleHostUninstall(model))
            viewContainer?.ShowInformation(
                I18NManager.GetResource(ExtensionsPageResources.ExtensionWillUninstallOnNextStartup),
                model.Name);
    }

    private void UninstallAllExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        var count = ExtensionService.ScheduleAllHostUninstalls();
        TopLevel.GetTopLevel(this)?.ViewContainer?.ShowInformation(count is 0
            ? I18NManager.GetResource(ExtensionsPageResources.NoExtensionsToUninstall)
            : I18NManager.GetResource(ExtensionsPageResources.MarkedExtensionsPendingUninstallFormatted, count));
    }

    private void UninstallOutdatedExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        var count = ExtensionService.ScheduleOutdatedHostUninstalls();
        TopLevel.GetTopLevel(this)?.ViewContainer?.ShowInformation(count is 0
            ? I18NManager.GetResource(ExtensionsPageResources.NoOutdatedExtensionsToUninstall)
            : I18NManager.GetResource(ExtensionsPageResources.MarkedOutdatedExtensionsPendingUninstallFormatted,
                count));
    }

    private void OpenExtensionsOnClick(object? sender, RoutedEventArgs e)
    {
        _ = TopLevel.GetTopLevel(this)?.Launcher.LaunchDirectoryInfoAsync(new DirectoryInfo(AppInfo.ExtensionsFolder));
    }

    private void ExtensionsHelpOnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is Control { Tag: Uri uri })
            _ = TopLevel.GetTopLevel(this)?.Launcher.LaunchUriAsync(uri);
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
