// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.IO;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using MaterialSymbols;
using Material3Expressive.Foundation.Overlays;
using Pixeval.I18N;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Views.Download;

public partial class DownloadItem : UserControl
{
    public event Action<DownloadItem, DownloadItemViewModel>? OpenIllustrationRequested;

    public DownloadItem() => InitializeComponent();

    private DownloadItemViewModel? ViewModel => DataContext as DownloadItemViewModel;

    private void OpenItemCommands(object? sender, RoutedEventArgs e) => ItemCommands.IsOpen = true;

    private void DismissItemCommands(object? sender, DismissRequestedEventArgs e) => ItemCommands.IsOpen = false;

    private async void ActionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        if (ViewModel is not { } vm)
            return;

        if (vm.ActionButtonSymbol is MaterialSymbolCodepoint.OpenInNew)
            await OpenPathAsync(vm.DownloadTask.OpenLocalDestination);
        else
            vm.ExecutePrimaryAction();
    }

    private void ResetItem_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        ViewModel?.DownloadTask.Reset();
    }

    private void CancelDownloadItem_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        ViewModel?.DownloadTask.Cancel();
    }

    private async void OpenDownloadLocationItem_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        if (ViewModel is not { } vm)
            return;

        var path = Path.GetDirectoryName(vm.DownloadTask.OpenLocalDestination);
        if (!string.IsNullOrWhiteSpace(path))
            await OpenPathAsync(path);
    }

    private void GoToPageItem_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        if (ViewModel is not { } vm)
            return;

        OpenIllustrationRequested?.Invoke(this, vm);
    }

    private async void CheckErrorMessageInDetail_OnClicked(object? sender, RoutedEventArgs e)
    {
        ItemCommands.IsOpen = false;
        if (ViewModel is not { } vm)
            return;

        if (TopLevel.GetTopLevel(this)?.ViewContainer is { } viewContainer)
            await viewContainer.AcknowledgeAsync(
                I18NManager.GetResource(DownloadItemResources.ErrorMessageDialogTitle),
                vm.DownloadTask.ErrorMessage);
    }

    private async Task OpenPathAsync(string path)
    {
        if (TopLevel.GetTopLevel(this) is not { Launcher: { } launcher })
            return;

        try
        {
            var directory = new DirectoryInfo(path);
            if (directory.Exists ? await launcher.LaunchDirectoryInfoAsync(directory)
                : File.Exists(path) && await launcher.LaunchFileInfoAsync(new FileInfo(path)))
                return;

            TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                I18NManager.GetResource(DownloadItemResources.ActionButtonContentOpen), path);
        }
        catch (Exception ex)
        {
            TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                I18NManager.GetResource(DownloadItemResources.ActionButtonContentOpen), ex.Message);
        }
    }
}
