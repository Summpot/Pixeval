// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections;
using System.Collections.Generic;
using System.ComponentModel;
using System.Linq;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Selection;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Interactivity;
using Mako.Model;
using Pixeval.I18N;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.Views.Viewers;

namespace Pixeval.Views.Download;

public partial class DownloadItemView : ContentPage, IDisposable
{
    public static readonly DirectProperty<DownloadItemView, int> SelectedCountProperty =
        AvaloniaProperty.RegisterDirect<DownloadItemView, int>(
            nameof(SelectedCount),
            view => view.SelectedCount);

    public static readonly DirectProperty<DownloadItemView, object?> DownloadItemsSourceProperty =
        AvaloniaProperty.RegisterDirect<DownloadItemView, object?>(
            nameof(DownloadItemsSource),
            view => view.DownloadItemsSource,
            (view, value) => view.DownloadItemsSource = value);

    public static readonly DirectProperty<DownloadItemView, bool> HasNoDownloadItemProperty =
        AvaloniaProperty.RegisterDirect<DownloadItemView, bool>(
            nameof(HasNoDownloadItem),
            view => view.HasNoDownloadItem);

    public static readonly DirectProperty<DownloadItemView, bool> DeleteLocalFilesProperty =
        AvaloniaProperty.RegisterDirect<DownloadItemView, bool>(
            nameof(DeleteLocalFiles),
            view => view.DeleteLocalFiles,
            (view, value) => view.DeleteLocalFiles = value);

    private INotifyPropertyChanged? _subscribedItemsSource;

    private bool _isDisposed;

    public DownloadFolderViewModel? Folder => (DataContext as DownloadItemPageViewModel)?.Folder;

    public int SelectedCount
    {
        get;
        private set => SetAndRaise(SelectedCountProperty, ref field, value);
    }

    public object? DownloadItemsSource
    {
        get;
        private set => SetAndRaise(DownloadItemsSourceProperty, ref field, value);
    }

    public bool HasNoDownloadItem
    {
        get;
        private set => SetAndRaise(HasNoDownloadItemProperty, ref field, value);
    } = true;

    public bool DeleteLocalFiles
    {
        get;
        set => SetAndRaise(DeleteLocalFilesProperty, ref field, value);
    }

    public static FuncValueConverter<int, string> SelectionCountLabelConverter { get; } =
        new(count => I18NManager.GetResource(DownloadPageResources.SelectedCountFormatted, count));

    public DownloadItemView() => InitializeComponent();

    public DownloadItemView(DownloadItemPageViewModel viewModel)
        : this()
    {
        DataContext = viewModel;
        if (viewModel.Folder is { } folder)
            Header = folder.Title;
    }

    public void SelectAll() => ListBox.SelectAll();

    public void UnselectAll() => ListBox.UnselectAll();

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        if (_isDisposed)
            return;

        UpdateItemsSourceSubscription();
        RaiseEvent(new ViewModelDisposalEventArgs(ViewModelDisposal.ViewModelDisposalEvent, this));
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        base.OnDataContextChanged(e);
        if (_isDisposed)
            return;

        UpdateItemsSourceSubscription();
        if (DataContext is DownloadItemPageViewModel { Folder: { } folder })
            Header = folder.Title;
    }

    private void DownloadItem_OnOpenIllustrationRequested(DownloadItem sender, DownloadItemViewModel viewModel)
    {
        if (TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        if (viewModel.Entry is Novel novel)
            viewContainer.CreateNovelPage(novel.Id);
        else
            viewContainer.CreateIllustrationPage(viewModel.Entry);
    }

    private void FilterTextBox_OnKeyDown(object? sender, KeyEventArgs e)
    {
        if (DataContext is not DownloadItemPageViewModel vm
            || e.Key is not Key.Enter
            || sender is not TextBox { Text: var filterText })
            return;

        vm.FilterText = filterText;
        vm.CurrentOption = string.IsNullOrWhiteSpace(filterText)
            ? DownloadListOption.AllQueued
            : DownloadListOption.CustomSearch;
    }

    private void PauseAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        ExecuteForSelectedDownloadTasks(item => item.DownloadTask.Pause());

    private void ResumeAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        ExecuteForSelectedDownloadTasks(item => item.DownloadTask.Resume());

    private void CancelAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        ExecuteForSelectedDownloadTasks(item => item.DownloadTask.Cancel());

    private void ResetAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        ExecuteForSelectedDownloadTasks(item => item.DownloadTask.Reset());

    private void DeleteAllButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        var tasks = GetSelectedEntries().SelectMany(entry => entry.DownloadItems).Select(item => item.DownloadTask).ToArray();
        if (tasks.Length == 0)
            return;

        var removed = 0;
        var failedDeletes = 0;
        var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;
        foreach (var task in tasks)
        {
            if (DeleteLocalFiles)
            {
                try
                {
                    task.Delete();
                }
                catch
                {
                    // Keep removing the requested records even if a task's local files are locked.
                    failedDeletes++;
                }
            }
            if (manager.TryRemoveTask(task))
                removed++;
        }

        UnselectAll();
        BulkCommands.IsOpen = false;
        var container = TopLevel.GetTopLevel(this)?.ViewContainer;
        var title = I18NManager.GetResource(DownloadPageResources.DeleteDownloadHistoryRecordsFormatted, removed);
        if (failedDeletes > 0)
            container?.ShowWarning(title, I18NManager.GetResource(DownloadPageResources.LocalFileRemovalFailedFormatted, failedDeletes));
        else
            container?.ShowSuccess(title);
    }

    private void SelectAllButton_OnClicked(object? sender, RoutedEventArgs e) => SelectAll();

    private void InvertSelectionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        var autoScroll = ListBox.AutoScrollToSelectedItem;
        ListBox.AutoScrollToSelectedItem = false;
        try
        {
            using var operation = ListBox.Selection.BatchUpdate();
            for (var i = 0; i < ListBox.Items.Count; i++)
            {
                if (ListBox.Selection.IsSelected(i))
                    ListBox.Selection.Deselect(i);
                else
                    ListBox.Selection.Select(i);
            }
        }
        finally
        {
            ListBox.AutoScrollToSelectedItem = autoScroll;
        }
    }

    private void CancelSelectButton_OnClicked(object? sender, RoutedEventArgs e) => UnselectAll();

    private void FilterGrid_OnSizeChanged(object? sender, SizeChangedEventArgs e)
    {
        var compact = e.NewSize.Width < 760;
        FilterGrid.ColumnDefinitions = new ColumnDefinitions(compact ? "*" : "180,*,Auto");
        Grid.SetColumn(FilterTextBox, compact ? 0 : 1);
        Grid.SetRow(FilterTextBox, compact ? 1 : 0);
        Grid.SetColumn(DeleteLocalFilesCheckBox, compact ? 0 : 2);
        Grid.SetRow(DeleteLocalFilesCheckBox, compact ? 2 : 0);
    }

    private void UpdateItemsSourceSubscription() =>
        SetDownloadItemsSource((DataContext as DownloadItemPageViewModel)?.View);

    private void ItemsSource_OnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(ICollection.Count))
            UpdateHasNoDownloadItem();
    }

    private void UpdateHasNoDownloadItem() =>
        HasNoDownloadItem = DownloadItemsSource is not ICollection collection || collection.Count is 0;

    private void SetDownloadItemsSource(object? source)
    {
        if (ReferenceEquals(DownloadItemsSource, source))
        {
            UpdateHasNoDownloadItem();
            return;
        }

        UnsubscribeFromItemsSource();
        DownloadItemsSource = source;
        _subscribedItemsSource = source as INotifyPropertyChanged;
        _subscribedItemsSource?.PropertyChanged += ItemsSource_OnPropertyChanged;
        UpdateHasNoDownloadItem();
    }

    private void UnsubscribeFromItemsSource()
    {
        if (_subscribedItemsSource is not null)
            _subscribedItemsSource.PropertyChanged -= ItemsSource_OnPropertyChanged;
        _subscribedItemsSource = null;
    }

    private IReadOnlyList<IDownloadListEntryViewModel> GetSelectedEntries() =>
        [.. ListBox.SelectedItems?.OfType<IDownloadListEntryViewModel>() ?? []];

    private void ExecuteForSelectedDownloadTasks(Action<DownloadItemViewModel> action)
    {
        foreach (var item in GetSelectedEntries())
            foreach (var downloadItem in item.DownloadItems)
                action(downloadItem);
    }

    private void ListBox_OnSelectionChanged(object? sender, SelectionChangedEventArgs e) =>
        SelectedCount = ListBox.SelectedItems?.OfType<IDownloadListEntryViewModel>().Count() ?? 0;

    /// <inheritdoc />
    public void Dispose()
    {
        GC.SuppressFinalize(this);
        if (_isDisposed)
            return;

        _isDisposed = true;
        UnsubscribeFromItemsSource();
        if (DataContext is IDisposable disposable)
            disposable.Dispose();
    }
}
