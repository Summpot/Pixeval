// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Threading;
using Avalonia;
using Avalonia.Collections;
using Avalonia.Controls;
using Avalonia.Controls.Selection;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Filters;
using Pixeval.Localization;
using Pixeval.Mako;
using Pixeval.Pixiv;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Views.Works;

/// <summary>
/// 所有插画集合通用的容器
/// </summary>
public partial class WorkContainer : UserControl
{
    private WorkContainerFilterCoordinator? _filterCoordinator;
    private readonly BatchChannelState _bookmarkChannel;
    private readonly BatchChannelState _saveChannel;
    private readonly BatchChannelState _openInBrowserChannel;
    private readonly BatchChannelState[] _batchChannels;
    private IUserSessionService? _accountSession;
    private Action<TokenUser?>? _accountObserver;
    private AccountObserverState? _accountState;

    internal sealed class AccountObserverState(long accountId)
    {
        public long AccountId = accountId;
        public long Epoch;
    }

    internal sealed class BatchChannelState(Action<bool> setPending)
    {
        public CancellationTokenSource? Lifetime;
        public object? Batch;
        public long AccountId;
        public long AccountEpoch;

        public void Cancel()
        {
            var lifetime = Lifetime;
            Lifetime = null;
            Batch = null;
            setPending(false);
            lifetime?.Cancel();
            lifetime?.Dispose();
        }

        public CancellationToken AcquireToken(IUserSessionService? session, AccountObserverState? accountState)
        {
            var currentAccountId = session?.CurrentUserId ?? 0;
            var accountEpoch = accountState is { } state ? Volatile.Read(ref state.Epoch) : 0;
            if (AccountId != currentAccountId || AccountEpoch != accountEpoch)
            {
                Cancel();
                AccountId = currentAccountId;
                AccountEpoch = accountEpoch;
            }

            return (Lifetime ??= new()).Token;
        }
    }

    public static readonly DirectProperty<WorkContainer, bool> IsBookmarkBatchPendingProperty =
        AvaloniaProperty.RegisterDirect<WorkContainer, bool>(nameof(IsBookmarkBatchPending), o => o.IsBookmarkBatchPending);

    public bool IsBookmarkBatchPending
    {
        get;
        internal set => SetAndRaise(IsBookmarkBatchPendingProperty, ref field, value);
    }

    public static readonly DirectProperty<WorkContainer, bool> IsSaveBatchPendingProperty =
        AvaloniaProperty.RegisterDirect<WorkContainer, bool>(nameof(IsSaveBatchPending), o => o.IsSaveBatchPending);

    public bool IsSaveBatchPending
    {
        get;
        internal set => SetAndRaise(IsSaveBatchPendingProperty, ref field, value);
    }

    public static readonly DirectProperty<WorkContainer, bool> IsOpenInBrowserBatchPendingProperty =
        AvaloniaProperty.RegisterDirect<WorkContainer, bool>(nameof(IsOpenInBrowserBatchPending), o => o.IsOpenInBrowserBatchPending);

    public bool IsOpenInBrowserBatchPending
    {
        get;
        internal set => SetAndRaise(IsOpenInBrowserBatchPendingProperty, ref field, value);
    }

    public static readonly DirectProperty<WorkContainer, bool> IsRefreshEnabledProperty = AvaloniaProperty.RegisterDirect<WorkContainer, bool>(
        nameof(IsRefreshEnabled),
        o => o.IsRefreshEnabled,
        (o, v) => o.IsRefreshEnabled = v);

    public static readonly DirectProperty<WorkContainer, bool> IsCommandBarCollapsedProperty = AvaloniaProperty.RegisterDirect<WorkContainer, bool>(
        nameof(IsCommandBarCollapsed),
        o => o.IsCommandBarCollapsed,
        (o, v) => o.IsCommandBarCollapsed = v);

    public bool IsCommandBarCollapsed
    {
        get;
        set => SetAndRaise(IsCommandBarCollapsedProperty, ref field, value);
    }

    public bool IsRefreshEnabled
    {
        get;
        set
        {
            if (field == value)
                return;

            _ = SetAndRaise(IsRefreshEnabledProperty, ref field, value);
            UpdateRefreshButton();
            return;

            void UpdateRefreshButton()
            {
                if (IsRefreshEnabled)
                {
                    if (!RightToolBar.SecondaryCommands.Contains(RefreshButton))
                        RightToolBar.SecondaryCommands.Insert(0, RefreshButton);

                    return;
                }

                _ = RightToolBar.SecondaryCommands.Remove(RefreshButton);
            }
        }
    } = true;

    public event EventHandler<RoutedEventArgs>? RefreshRequested;

    public AvaloniaList<Control> CommandBarElements { get; } = [];

    public AvaloniaList<ICommandBarElement> CommandBarSubElements { get; } = [];

    private WorkContainerFilterCoordinator FilterCoordinator =>
        _filterCoordinator ??= new WorkContainerFilterCoordinator(this.GetRequiredUiService<LocalizedFilterSession>());

    internal BatchChannelState BookmarkChannel => _bookmarkChannel;

    internal BatchChannelState SaveChannel => _saveChannel;

    internal BatchChannelState OpenInBrowserChannel => _openInBrowserChannel;

    internal AccountObserverState? AccountState => _accountState;

    internal IUserSessionService? AccountSession => _accountSession;

    public WorkContainer()
    {
        _bookmarkChannel = new(value => IsBookmarkBatchPending = value);
        _saveChannel = new(value => IsSaveBatchPending = value);
        _openInBrowserChannel = new(value => IsOpenInBrowserBatchPending = value);
        _batchChannels = [_bookmarkChannel, _saveChannel, _openInBrowserChannel];
        InitializeComponent();

        CommandBarElements.CollectionChanged += (_, e) =>
        {
            if (e is { Action: NotifyCollectionChangedAction.Add, NewItems: { } newItems })
                foreach (Control argsNewItem in newItems)
                    ExtraCommandsBar.Children.Insert(0, argsNewItem);
            else
                throw new ArgumentException("This collection does not support operations except the Add");
        };

        CommandBarSubElements.CollectionChanged += (_, e) =>
        {
            if (e is { Action: NotifyCollectionChangedAction.Add, NewItems: { } newItems })
                foreach (ICommandBarElement argsNewItem in newItems)
                    RightToolBar.SecondaryCommands.Add(argsNewItem);
            else
                throw new ArgumentException("This collection does not support operations except the Add");
        };
    }

    internal bool IsCurrent(CancellationToken token, long accountId, long accountEpoch, AccountObserverState? accountState) =>
        !token.IsCancellationRequested
        && IsLoaded
        && (_accountSession?.CurrentUserId ?? 0) == accountId
        && accountState is { } state
        && ReferenceEquals(_accountState, state)
        && Volatile.Read(ref state.Epoch) == accountEpoch;

    internal void RestoreBatchFocus(CommandBarButton button)
    {
        if (!IsLoaded)
            return;

        if (button is { IsEffectivelyVisible: true, IsEffectivelyEnabled: true })
        {
            _ = button.Focus();
            return;
        }

        if (SelectionToolBar.IsOpen)
            SelectionToolBar.IsOpen = false;
        if (SelectionToggleButton is { IsEffectivelyVisible: true, IsEffectivelyEnabled: true })
            _ = SelectionToggleButton.Focus();
    }

    internal void CancelAllBatches()
    {
        foreach (var channel in _batchChannels)
            channel.Cancel();
    }

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        CancelAllBatches();
        if (_accountSession is { } existingSession && _accountObserver is { } existingObserver)
            existingSession.UserRefreshed -= existingObserver;

        _accountSession = this.GetUiService<IUserSessionService>() ?? App.AppViewModel?.UserSession;
        var accountId = _accountSession?.CurrentUserId ?? 0;
        var state = new AccountObserverState(accountId);
        _accountState = state;
        foreach (var channel in _batchChannels)
        {
            channel.AccountId = accountId;
            channel.AccountEpoch = 0;
        }

        if (_accountSession is not { } session)
        {
            _accountObserver = null;
            return;
        }

        Action<TokenUser?> observer = null!;
        observer = user =>
        {
            if (!ReferenceEquals(Volatile.Read(ref _accountObserver), observer))
                return;

            var newAccountId = long.TryParse(user?.Id, out var parsed) ? parsed : 0;
            if (Interlocked.Exchange(ref state.AccountId, newAccountId) == newAccountId)
                return;

            var bookmarkLifetime = Volatile.Read(ref _bookmarkChannel.Lifetime);
            var saveLifetime = Volatile.Read(ref _saveChannel.Lifetime);
            var openInBrowserLifetime = Volatile.Read(ref _openInBrowserChannel.Lifetime);
            // An already executing observer from a previous attachment only
            // advances its own state, never a newly mounted page's generation.
            Interlocked.Increment(ref state.Epoch);

            void ApplyCancellation()
            {
                if (!ReferenceEquals(_accountObserver, observer))
                    return;

                // Do not cancel a new operation accepted after this event, or
                // a same-account OAuth renewal between two batch requests.
                if (ReferenceEquals(_bookmarkChannel.Lifetime, bookmarkLifetime))
                    _bookmarkChannel.Cancel();
                if (ReferenceEquals(_saveChannel.Lifetime, saveLifetime))
                    _saveChannel.Cancel();
                if (ReferenceEquals(_openInBrowserChannel.Lifetime, openInBrowserLifetime))
                    _openInBrowserChannel.Cancel();
                var currentId = session.CurrentUserId;
                foreach (var channel in _batchChannels)
                    channel.AccountId = currentId;
            }

            if (Dispatcher.UIThread.CheckAccess())
                ApplyCancellation();
            else
                Dispatcher.UIThread.Post(ApplyCancellation);
        };
        _accountObserver = observer;
        session.UserRefreshed += observer;
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        if (_accountSession is { } session && _accountObserver is { } observer)
            session.UserRefreshed -= observer;
        _accountSession = null;
        _accountObserver = null;
        _accountState = null;
        CancelAllBatches();
        base.OnUnloaded(e);
    }

    private void SelectAllToggleButton_OnClicked(object? sender, RoutedEventArgs e) =>
        WorkView.WorkListBox.SelectAll();

    private void InvertSelectionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        var listBox = WorkView.WorkListBox;
        using var operation = listBox.Selection.BatchUpdate();
        for (var i = 0; i < listBox.Items.Count; i++)
        {
            if (listBox.Selection.IsSelected(i))
                listBox.Selection.Deselect(i);
            else
                listBox.Selection.Select(i);
        }
    }

    private void CancelSelectionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        var fromOverflow = SelectionToolBar.IsOpen;
        SelectionToolBar.IsOpen = false;
        WorkView.WorkListBox.UnselectAll();
        if (fromOverflow)
            _ = SelectionToggleButton.Focus();
    }

    private void SortOptionComboBox_OnSelectionChanged(SymbolComboBox sender, EventArgs e) => SetSortOption();

    private void WorkView_OnDataContextChanged(object? sender, EventArgs args)
    {
        CancelAllBatches();
        DataContext = (sender as Control)?.DataContext;
        _filterCoordinator?.ResetFilterValueCompletions();
        SetSortOption();
    }

    public void SetSortOption()
    {
        if (DataContext is IOperableViewViewModel vm && SortOptionComboBox.GetSelectedValue<LocalSortOption>() is var sortOption)
        {
            vm.SetSortOption(sortOption);
            ScrollToTop();
        }
    }

    private void ScrollToTop()
    {
        if (WorkView.WorkListBox.Scroll is { } scrollView)
            scrollView.Offset = new(0, 0);
    }

    private void AddAllToBookmarkButton_OnClicked(object? sender, RoutedEventArgs e) =>
        _ = WorkContainerBatchOperations.AddAllToBookmarkAsync(this, DataContext as IOperableViewViewModel);

    private void AddAllToBookmarkButton_OnRightClicked(object? sender, ContextRequestedEventArgs e) =>
        _ = WorkContainerBatchOperations.RequestAddToBookmarkWithTagSelectorAsync(AddAllToBookmarkButton, DataContext as IOperableViewViewModel, null);

    private void SaveAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        _ = WorkContainerBatchOperations.SaveAllAsync(this, DataContext as IOperableViewViewModel);

    private void OpenAllInBrowserButton_OnClicked(object? sender, RoutedEventArgs e) =>
        _ = WorkContainerBatchOperations.OpenAllInBrowserAsync(this, DataContext as IOperableViewViewModel);

    private void RefreshButton_OnClick(object? sender, RoutedEventArgs e) => RefreshRequested?.Invoke(sender, e);

    private void WorkFilterAutoSuggestBox_OnSearchRequested(object? sender, WorkFilterSearchRequestedEventArgs e) =>
        FilterCoordinator.PerformSearch(DataContext as IOperableViewViewModel, WorkFilterAutoSuggestBox, this.Notifications, e.Text, e.CaretIndex);

    private FilterAnalysisResult AnalyzeFilter(string? text, int caret) =>
        this.GetUiService<LocalizedFilterSession>() is null ? FilterAnalysisResult.Empty
            : FilterCoordinator.AnalyzeFilter(DataContext as IOperableViewViewModel, text, caret);

    public void ResetSource(IAsyncEnumerable<object> source, SimpleWorkKind workType)
    {
        CancelAllBatches();
        WorkView.ResetSource(source, workType);
    }

    public void SetViewModel(IWorkViewViewModel viewModel)
    {
        CancelAllBatches();
        WorkView.SetViewModel(viewModel);
    }

    public void SetSource(IReadOnlyCollection<object> source, SimpleWorkKind workType, bool needRefreshOnOpen = false)
    {
        CancelAllBatches();
        WorkView.SetSource(source, workType, needRefreshOnOpen);
    }

    public static readonly FuncValueConverter<int, string> CancelSelectionButtonConverter = new(i => i > 0
        ? Strings.WorkContainerCancelSelectionButtonFormatted(count: i)
        : Strings.WorkContainerCancelSelectionButtonDefaultLabel());
}
