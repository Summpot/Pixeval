// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.ComponentModel;
using System.Threading;
using Microsoft.Extensions.DependencyInjection;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Pixiv;
using Pixeval.Mako;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Viewers;
using Pixeval.Views.Works;

namespace Pixeval.Views.Viewers;

public partial class NovelViewerPage : IconContentPage
{
    private NovelViewerPageViewModel ViewModel => (NovelViewerPageViewModel) DataContext!;
    private NovelViewerPageViewModel? _bookmarkReader;
    private Novel? _bookmarkTarget;
    private CancellationTokenSource? _bookmarkLifetime;

    private readonly List<ExtensionsHostModel> _observedExtensionHosts = [];

    private ExtensionService ExtensionService => this.GetRequiredUiService<ExtensionService>();

    public NovelViewerPage() : this(null)
    {
    }

    public NovelViewerPage(NovelViewerPageViewModel? viewModel)
    {
        DataContext = viewModel;
        InitializeComponent();
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);

        _ = KeyboardShortcut.TryExecute(e, Key.Left, ViewModel.PrevCommand)
            || KeyboardShortcut.TryExecute(e, Key.Right, ViewModel.NextCommand)
            || KeyboardShortcut.TryExecute(e, Key.Up, ViewModel.PrevWorkCommand)
            || KeyboardShortcut.TryExecute(e, Key.Down, ViewModel.NextWorkCommand);
    }

    private void PrevButton_OnRightClick(object? sender, ContextRequestedEventArgs e) => ViewModel.PrevWorkCommand.Execute(null);

    private void NextButton_OnRightClick(object? sender, ContextRequestedEventArgs e) => ViewModel.NextWorkCommand.Execute(null);

    private void MarkdownBox_OnHyperlinkClicked(object? sender, MarkdownHyperlinkClickedEventArgs e)
    {
        if (!TryParsePageLink(e.Url, out var pageIndex))
            return;

        e.Handled = true;

        if (pageIndex >= 0 && pageIndex < ViewModel.PageCount)
            ViewModel.CurrentPageIndex = pageIndex;
    }

    private void AddToBookmarkButton_OnClick(object? sender, ContextRequestedEventArgs e) =>
        this.RunInteraction(() => AddToBookmarkButton_OnClickAsync(sender, e));

    private async Task AddToBookmarkButton_OnClickAsync(object? sender, ContextRequestedEventArgs e)
    {
        if (!IsLoaded || sender is not Control c || ViewModel.CurrentNovel is not { Id: var id } target)
            return;

        e.Handled = true;
        CancelBookmark();
        _bookmarkReader = ViewModel;
        _bookmarkTarget = target;
        _bookmarkReader.PropertyChanged += BookmarkReaderOnPropertyChanged;
        _bookmarkLifetime = new();
        var token = _bookmarkLifetime.Token;
        await BookmarkTagSelectorFlyoutHelper.ShowAsync(
            c,
            SimpleWorkKind.Novel,
            id,
            async selection =>
            {
                if (token.IsCancellationRequested)
                    return;
                await AddToBookmarkAsync(selection);
            },
            PlacementMode.Bottom,
            token);
    }

    private async Task AddToBookmarkAsync((bool IsPrivate, IReadOnlyList<string>? Tags) e)
    {
        if (ViewModel.CurrentNovel is { } current)
        {
            await this.GetRequiredUiService<WorkCommands>().AddToBookmarkCommand.ExecuteAsync(new BookmarkRequest(current, e.IsPrivate, e.Tags));
            this.Notifications.ShowSuccess(
                Strings.MiscAddedToBookmark());
        }
    }

    private void BookmarkReaderOnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(NovelViewerPageViewModel.CurrentNovel)
            && !Equals(_bookmarkTarget, _bookmarkReader?.CurrentNovel))
            CancelBookmark();
    }

    private void CancelBookmark()
    {
        if (_bookmarkReader is { } reader)
            reader.PropertyChanged -= BookmarkReaderOnPropertyChanged;
        _bookmarkReader = null;
        _bookmarkTarget = null;
        _bookmarkLifetime?.Cancel();
        _bookmarkLifetime?.Dispose();
        _bookmarkLifetime = null;
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        CancelBookmark();
        base.OnDataContextChanged(e);
    }

    private static bool TryParsePageLink(string url, out int pageIndex)
    {
        pageIndex = 0;
        var link = url.StartsWith('#') ? url[1..] : url;

        if (!link.StartsWith("page", StringComparison.OrdinalIgnoreCase))
            return false;

        return int.TryParse(link[4..], out pageIndex);
    }

    #region Disposal

    /// <inheritdoc />
    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);

        ExtensionService.HostModels.CollectionChanged += ExtensionHostsOnCollectionChanged;
        ObserveExtensionHosts();
        RaiseEvent(new ViewModelDisposalEventArgs(ViewModelDisposal.ViewModelDisposalEvent, ViewModel));
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        CancelBookmark();
        ExtensionService.HostModels.CollectionChanged -= ExtensionHostsOnCollectionChanged;
        foreach (var host in _observedExtensionHosts)
            host.PropertyChanged -= ExtensionHostOnPropertyChanged;
        _observedExtensionHosts.Clear();
        base.OnUnloaded(e);
    }

    private void ExtensionHostsOnCollectionChanged(object? sender, NotifyCollectionChangedEventArgs e) => ObserveExtensionHosts();

    private void ObserveExtensionHosts()
    {
        foreach (var host in _observedExtensionHosts)
            host.PropertyChanged -= ExtensionHostOnPropertyChanged;
        _observedExtensionHosts.Clear();
        _observedExtensionHosts.AddRange(ExtensionService.HostModels);
        foreach (var host in _observedExtensionHosts)
            host.PropertyChanged += ExtensionHostOnPropertyChanged;
        ViewModel.RefreshTranslationAvailability();
    }

    private void ExtensionHostOnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(ExtensionsHostModel.IsActive))
            ViewModel.RefreshTranslationAvailability();
    }

    #endregion
}
