// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.ComponentModel;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Threading;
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
    private CancellationTokenSource? _sheetLifetime;
    private NovelViewerPageViewModel ViewModel => (NovelViewerPageViewModel) DataContext!;
    private NovelViewerPageViewModel? _bookmarkReader;
    private Mako.Novel? _bookmarkTarget;
    private CancellationTokenSource? _bookmarkLifetime;

    private readonly List<ExtensionsHostModel> _observedExtensionHosts = [];
    private NovelViewerPageViewModel? _observedReader;
    private ExtensionService? _observedExtensionService;
    private (long Novel, int Page)? _readingPosition;

    private void ReaderOnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(NovelViewerPageViewModel.NovelId) or nameof(NovelViewerPageViewModel.CurrentPageIndex))
            UpdateReadingPosition();
    }

    private void UpdateReadingPosition()
    {
        if (_observedReader is not { } model)
            return;
        var position = (model.NovelId, model.CurrentPageIndex);
        if (_readingPosition == position)
            return;
        _readingPosition = position;
        // Run after the Markdown binding has rebuilt the document. Theme changes,
        // translation toggles and a temporary tab switch retain their scroll position.
        Dispatcher.UIThread.Post(() =>
        {
            if (ReferenceEquals(_observedReader, model) && _readingPosition == position)
                ReaderMarkdown.ScrollValue = default;
        });
    }

    private ExtensionService ExtensionService => this.GetRequiredUiService<ExtensionService>();

    public NovelViewerPage() : this(null)
    {
    }

    public NovelViewerPage(NovelViewerPageViewModel? viewModel)
    {
        DataContext = viewModel;
        InitializeComponent();
        TabPagePresenter.ObserveActivity(this, null, () =>
        {
            _sheetLifetime?.Cancel();
            CancelBookmark();
        });
    }

    private void ToggleInformation(object? sender, RoutedEventArgs e)
    {
        InfoPane.IsVisible = !InfoPane.IsVisible;
        this.GetRequiredUiService<PixevalSettings>().OpenWorkInfo = InfoPane.IsVisible;
    }

    private void ToggleNovelList(object? sender, RoutedEventArgs e) => ViewModel.IsBottomListOpen = !ViewModel.IsBottomListOpen;

    private async void OpenTypography(object? sender, RoutedEventArgs e) => await OpenSheetAsync(0, Strings.MainPageTabSettings());

    private async void OpenTranslation(object? sender, RoutedEventArgs e) => await OpenSheetAsync(1, Strings.NovelViewerPageTranslateFullText());

    private async void OpenExport(object? sender, RoutedEventArgs e) => await OpenSheetAsync(2, Strings.EntryItemSave());

    private async Task OpenSheetAsync(int section, string title)
    {
        if (_sheetLifetime is not null || TopLevel.GetTopLevel(this)?.ViewContainer is not { } container)
            return;
        using var lifetime = new CancellationTokenSource();
        _sheetLifetime = lifetime;
        var editor = new NovelReaderSheet(ViewModel, section);
        try
        {
            await container.ShowReadingSheetAsync(title, editor, lifetime.Token);
        }
        finally
        {
            editor.ReleaseSettings();
            _sheetLifetime = null;
        }
    }

    private void ReaderLayout_OnSizeChanged(object? sender, SizeChangedEventArgs e)
    {
        var narrow = e.NewSize.Width < 720;
        Grid.SetColumn(ReaderSurface, narrow ? 0 : 1);
        Grid.SetColumnSpan(ReaderSurface, narrow ? 2 : 1);
        InfoPane.Width = Math.Min(360, e.NewSize.Width);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);

        if (KeyboardShortcut.IsEditableTextInput(e.Source))
            return;

        _ = KeyboardShortcut.TryExecute(e, Key.Left, ViewModel.PrevCommand)
            || KeyboardShortcut.TryExecute(e, Key.Right, ViewModel.NextCommand)
            || KeyboardShortcut.TryExecute(e, Key.Up, ViewModel.PrevWorkCommand)
            || KeyboardShortcut.TryExecute(e, Key.Down, ViewModel.NextWorkCommand);
    }

    private void PrevButton_OnRightClick(object? sender, ContextRequestedEventArgs e)
    {
        if (ViewModel.PrevWorkCommand.CanExecute(null))
        {
            ViewModel.PrevWorkCommand.Execute(null);
            e.Handled = true;
        }
    }

    private void NextButton_OnRightClick(object? sender, ContextRequestedEventArgs e)
    {
        if (ViewModel.NextWorkCommand.CanExecute(null))
        {
            ViewModel.NextWorkCommand.Execute(null);
            e.Handled = true;
        }
    }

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

    private bool _initializedInformationPane;

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        if (!_initializedInformationPane && this.GetUiService<PixevalSettings>() is { } settings)
        {
            _initializedInformationPane = true;
            InfoPane.IsVisible = settings.OpenWorkInfo;
        }

        _observedReader = ViewModel;
        _observedReader.PropertyChanged += ReaderOnPropertyChanged;
        UpdateReadingPosition();
        _observedExtensionService = ExtensionService;
        _observedExtensionService.HostModels.CollectionChanged += ExtensionHostsOnCollectionChanged;
        ObserveExtensionHosts();
        RaiseEvent(new ViewModelDisposalEventArgs(ViewModelDisposal.ViewModelDisposalEvent, ViewModel));
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        if (_observedReader is { } model)
            model.PropertyChanged -= ReaderOnPropertyChanged;
        _observedReader = null;
        if (_observedExtensionService is { } extensions)
            extensions.HostModels.CollectionChanged -= ExtensionHostsOnCollectionChanged;
        _observedExtensionService = null;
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
        if (_observedExtensionService is { } extensions)
            _observedExtensionHosts.AddRange(extensions.HostModels);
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
