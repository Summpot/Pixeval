// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Collections;
using Avalonia.Controls;
using Avalonia.Controls.Selection;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Misaki;
using Pixeval.Collections;
using Pixeval.Controls;
using Pixeval.Filters.Analysis;
using Pixeval.I18N;
using Pixeval.Models.Blocking;
using Pixeval.Models.Filters;
using Pixeval.Models.Options;
using Pixeval.Models.Pixiv;
using Pixeval.Native.Mako;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Views.Work;

/// <summary>
/// 所有插画集合通用的容器
/// </summary>
public partial class WorkContainer : UserControl
{
    private const string FilterDiagnosticResourcePrefix = "Filter.Diagnostics.";

    private IReadOnlyCollection<IWorkViewModel>? _filterCompletionSource;
    private int _filterCompletionSourceCount = -1;
    private IReadOnlyList<FilterCompletionDefinition> _tagValueCompletions = [];
    private IReadOnlyList<FilterCompletionDefinition> _authorValueCompletions = [];
    private readonly BatchChannelState _bookmarkChannel;
    private readonly BatchChannelState _saveChannel;
    private readonly BatchChannelState _openInBrowserChannel;
    private readonly BatchChannelState[] _batchChannels;
    private MakoClient? _accountClient;
    private EventHandler<MakoClient, TokenResponse?>? _accountObserver;
    private AccountObserverState? _accountState;

    private sealed class AccountObserverState(long accountId)
    {
        public long AccountId = accountId;
        public long Epoch;
    }

    private sealed class BatchChannelState(Action<bool> setPending)
    {
        public CancellationTokenSource? Lifetime;
        public object? Batch;
        public long? AccountId;
        public long AccountEpoch;

        public void Cancel()
        {
            Lifetime?.Cancel();
            Lifetime?.Dispose();
            Lifetime = null;
            Batch = null;
            setPending(false);
        }

        public CancellationToken AcquireToken(MakoClient? client, AccountObserverState? accountState)
        {
            var accountEpoch = accountState is { } state ? Volatile.Read(ref state.Epoch) : 0;
            if (AccountId != client?.Me?.Id || AccountEpoch != accountEpoch)
            {
                Cancel();
                AccountId = client?.Me?.Id;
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
        private set => SetAndRaise(IsBookmarkBatchPendingProperty, ref field, value);
    }

    public static readonly DirectProperty<WorkContainer, bool> IsSaveBatchPendingProperty =
        AvaloniaProperty.RegisterDirect<WorkContainer, bool>(nameof(IsSaveBatchPending), o => o.IsSaveBatchPending);

    public bool IsSaveBatchPending
    {
        get;
        private set => SetAndRaise(IsSaveBatchPendingProperty, ref field, value);
    }

    public static readonly DirectProperty<WorkContainer, bool> IsOpenInBrowserBatchPendingProperty =
        AvaloniaProperty.RegisterDirect<WorkContainer, bool>(nameof(IsOpenInBrowserBatchPending), o => o.IsOpenInBrowserBatchPending);

    public bool IsOpenInBrowserBatchPending
    {
        get;
        private set => SetAndRaise(IsOpenInBrowserBatchPendingProperty, ref field, value);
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

    /// <summary>
    /// The command elements that will appear at the left of the TopCommandBar
    /// </summary>
    public AvaloniaList<Control> CommandBarElements { get; } = [];

    public AvaloniaList<ICommandBarElement> CommandBarSubElements { get; } = [];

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

    private void SelectAllToggleButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        WorkView.WorkListBox.SelectAll();
    }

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

    private void SortOptionComboBox_OnSelectionChanged(SymbolComboBox sender, EventArgs e) => SetSortOption();

    private void WorkView_OnDataContextChanged(object? sender, EventArgs args)
    {
        DataContext = (sender as Control)?.DataContext;
        ResetFilterValueCompletions();
        SetSortOption();
    }

    public void SetSortOption()
    {
        if (DataContext is IOperableViewViewModel vm && SortOptionComboBox.GetSelectedValue<LocalSortOption>() is var sortOption)
        {
            vm.SetSortDescriptions(MakoHelper.GetSortDescription(sortOption));

            ScrollToTop();
        }
    }

    private void ScrollToTop()
    {
        if (WorkView.WorkListBox.Scroll is { } scrollView)
            scrollView.Offset = new(0, 0);
    }

    private async void AddAllToBookmarkButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (IsLoaded && DataContext is IOperableViewViewModel viewModel)
            await AddBatchToBookmarkAsync([.. viewModel.SelectedEntries], (false, null), BookmarkToken);
    }

    private async void AddAllToBookmarkButton_OnRightClicked(object? sender, ContextRequestedEventArgs e)
    {
        await ShowBookmarkTagSelectorAsync(AddAllToBookmarkButton, null);
    }

    private async void WorkView_OnRequestAddToBookmark(Control sender, IWorkViewModel e)
    {
        await ShowBookmarkTagSelectorAsync(sender, e);
    }

    private async Task ShowBookmarkTagSelectorAsync(Control placementTarget, IWorkViewModel? target)
    {
        if (!IsLoaded || target is null && (IsBookmarkBatchPending
            || DataContext is not IOperableViewViewModel { SelectedEntries.Count: > 0 }))
            return;

        var token = BookmarkToken;
        var accountId = _bookmarkChannel.AccountId;
        var accountEpoch = _bookmarkChannel.AccountEpoch;
        var accountState = _accountState;
        IWorkViewModel[] targets = target is null && DataContext is IOperableViewViewModel viewModel
            ? [.. viewModel.SelectedEntries]
            : [];
        var id = target is { Entry.Id: { } idStr } && long.TryParse(idStr, out var idLong) ? idLong : 0;
        var type = target is NovelItemViewModel || DataContext is NovelViewViewModel or SimpleOperableViewViewModel<NovelItemViewModel>
            ? SimpleWorkType.Novel
            : SimpleWorkType.Illustration;

        await BookmarkTagSelectorFlyoutHelper.ShowAsync(
            placementTarget,
            type,
            id,
            async e =>
            {
                if (!IsCurrent(token, accountId, accountEpoch, accountState))
                    return;
                if (target is null)
                    await AddBatchToBookmarkAsync(targets, e, token);
                else
                {
                    await target.AddToBookmarkCommand.ExecuteAsync((e.Tags, e.IsPrivate, this));
                    if (IsCurrent(token, accountId, accountEpoch, accountState) && target.LastBookmarkSucceeded)
                        TopLevel.GetTopLevel(this)?.ViewContainer?.ShowSuccess(I18NManager.GetResource(MiscResources.AddedToBookmark));
                }
            },
            PlacementMode.Bottom, token);
    }

    private CancellationToken BookmarkToken => _bookmarkChannel.AcquireToken(_accountClient, _accountState);

    private bool IsCurrent(CancellationToken token, long? accountId, long accountEpoch, AccountObserverState? accountState) =>
        !token.IsCancellationRequested && _accountClient is { } client && client.Me?.Id == accountId
        && accountState is { } state && ReferenceEquals(_accountState, state)
        && Volatile.Read(ref state.Epoch) == accountEpoch;

    private void RestoreBatchFocus(CommandBarButton button)
    {
        if (!IsLoaded)
            return;

        if (button.IsEffectivelyVisible && button.IsEffectivelyEnabled)
        {
            button.Focus();
            return;
        }

        if (SelectionToolBar.IsOpen)
            SelectionToolBar.IsOpen = false;
        if (SelectionToggleButton.IsEffectivelyVisible && SelectionToggleButton.IsEffectivelyEnabled)
            SelectionToggleButton.Focus();
    }

    private async Task AddBatchToBookmarkAsync(IReadOnlyList<IWorkViewModel> targets,
        (bool IsPrivate, IReadOnlyList<string>? Tags) selection, CancellationToken token)
    {
        if (IsBookmarkBatchPending || token.IsCancellationRequested || targets.Count == 0)
            return;

        var batch = new object();
        var accountId = _bookmarkChannel.AccountId;
        var accountEpoch = _bookmarkChannel.AccountEpoch;
        var accountState = _accountState;
        _bookmarkChannel.Batch = batch;
        IsBookmarkBatchPending = true;
        var tags = selection.Tags?.ToArray();
        var restoreConfirmationFocus = false;
        try
        {
            if (TopLevel.GetTopLevel(this)?.ViewContainer is { } viewContainer
                && targets.Count >= 20
                && await viewContainer.CreateOkCancelAsync(
                    I18NManager.GetResource(WorkContainerResources.SelectedTooManyItems.ForBookmarkTitle),
                    I18NManager.GetResource(WorkContainerResources.SelectedTooManyItems.Content), token) is not ContentDialogResult.Primary)
            {
                restoreConfirmationFocus = !token.IsCancellationRequested;
                return;
            }

            var completed = 0;
            foreach (var target in targets)
            {
                // A sent write can finish, but leaving this source must not send
                // further writes or report success in a later page lifetime.
                if (!IsCurrent(token, accountId, accountEpoch, accountState))
                    return;
                if (!target.AddToBookmarkCommand.CanExecute((tags, selection.IsPrivate, this))
                    || target.BookmarkCommand.IsRunning)
                    continue;
                await target.AddToBookmarkCommand.ExecuteAsync((tags, selection.IsPrivate, this));
                if (target.LastBookmarkSucceeded)
                    completed++;
            }
            if (IsCurrent(token, accountId, accountEpoch, accountState) && completed > 0)
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowSuccess(I18NManager.GetResource(WorkContainerResources.AddedAllToBookmarkContentFormatted, completed));
        }
        finally
        {
            if (ReferenceEquals(_bookmarkChannel.Batch, batch))
            {
                _bookmarkChannel.Batch = null;
                IsBookmarkBatchPending = false;
                if (restoreConfirmationFocus && !token.IsCancellationRequested)
                    RestoreBatchFocus(AddAllToBookmarkButton);
            }
        }
    }

    private async Task RunBatchAsync(
        BatchChannelState channel,
        Action<bool> setPending,
        CommandBarButton button,
        int confirmThresholdInclusive,
        string confirmTitleKey,
        string confirmContentKey,
        Func<IWorkViewModel[], Func<bool>, Task> executeAsync)
    {
        if (!IsLoaded || channel.Batch is not null
            || DataContext is not IOperableViewViewModel { SelectedEntries.Count: > 0 } viewModel)
            return;

        IWorkViewModel[] targets = [.. viewModel.SelectedEntries];
        var token = channel.AcquireToken(_accountClient, _accountState);
        if (token.IsCancellationRequested)
            return;

        var batch = new object();
        var accountId = channel.AccountId;
        var accountEpoch = channel.AccountEpoch;
        var accountState = _accountState;
        channel.Batch = batch;
        setPending(true);
        var restoreConfirmationFocus = false;
        try
        {
            if (targets.Length >= confirmThresholdInclusive
                && TopLevel.GetTopLevel(this)?.ViewContainer is { } viewContainer
                && await viewContainer.CreateOkCancelAsync(
                    I18NManager.GetResource(confirmTitleKey),
                    I18NManager.GetResource(confirmContentKey),
                    token) is not ContentDialogResult.Primary)
            {
                restoreConfirmationFocus = !token.IsCancellationRequested;
                return;
            }

            if (!IsCurrent(token, accountId, accountEpoch, accountState))
                return;

            await executeAsync(targets, () => IsCurrent(token, accountId, accountEpoch, accountState));
        }
        finally
        {
            if (ReferenceEquals(channel.Batch, batch))
            {
                channel.Batch = null;
                setPending(false);
                if (restoreConfirmationFocus && !token.IsCancellationRequested)
                    RestoreBatchFocus(button);
            }
        }
    }

    private void CancelAllBatches()
    {
        foreach (var channel in _batchChannels)
            channel.Cancel();
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        CancelAllBatches();
        base.OnDataContextChanged(e);
    }

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _accountClient = App.AppViewModel.MakoClient;
        var accountId = _accountClient.Me?.Id;
        var state = new AccountObserverState(accountId ?? 0);
        _accountState = state;
        foreach (var channel in _batchChannels)
        {
            channel.AccountId = accountId;
            channel.AccountEpoch = 0;
        }
        EventHandler<MakoClient, TokenResponse?> observer = null!;
        observer = (client, response) =>
        {
            if (!ReferenceEquals(Volatile.Read(ref _accountObserver), observer))
                return;
            var newAccountId = response?.User.Id ?? 0;
            if (Interlocked.Exchange(ref state.AccountId, newAccountId) == newAccountId)
                return;
            var bookmarkLifetime = Volatile.Read(ref _bookmarkChannel.Lifetime);
            var saveLifetime = Volatile.Read(ref _saveChannel.Lifetime);
            var openInBrowserLifetime = Volatile.Read(ref _openInBrowserChannel.Lifetime);
            // An already executing observer from a previous attachment only
            // advances its own state, never a newly mounted page's generation.
            Interlocked.Increment(ref state.Epoch);
            Dispatcher.UIThread.Post(() =>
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
                var currentId = client.Me?.Id;
                foreach (var channel in _batchChannels)
                    channel.AccountId = currentId;
            });
        };
        _accountObserver = observer;
        _accountClient.TokenRefreshed += observer;
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        if (_accountClient is { } client)
            client.TokenRefreshed -= _accountObserver;
        _accountClient = null;
        _accountObserver = null;
        _accountState = null;
        CancelAllBatches();
        base.OnUnloaded(e);
    }

    private async void SaveAllButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        await RunBatchAsync(
            _saveChannel,
            value => IsSaveBatchPending = value,
            SaveAllButton,
            20,
            WorkContainerResources.SelectedTooManyItems.ForSaveTitle,
            WorkContainerResources.SelectedTooManyItems.Content,
            (targets, isCurrent) =>
            {
                var queuedCount = 0;
                foreach (var target in targets)
                {
                    if (!isCurrent())
                        return Task.CompletedTask;
                    if (BlockedContentHelper.IsBlockedPlaceholder(target.Entry)
                        || !target.SaveCommand.CanExecute(null))
                        continue;
                    target.SaveCommand.Execute(null);
                    queuedCount++;
                }

                if (queuedCount > 0 && isCurrent())
                    TopLevel.GetTopLevel(this)?.ViewContainer?.ShowInformation(
                        I18NManager.GetResource(WorkContainerResources.DownloadItemsQueuedFormatted, queuedCount));
                return Task.CompletedTask;
            });
    }

    private async void OpenAllInBrowserButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        await RunBatchAsync(
            _openInBrowserChannel,
            value => IsOpenInBrowserBatchPending = value,
            OpenAllInBrowserButton,
            16,
            WorkContainerResources.SelectedTooManyItems.ForOpenInBrowser.Title,
            WorkContainerResources.SelectedTooManyItems.ForOpenInBrowser.Content,
            async (targets, isCurrent) =>
            {
                foreach (var selectedEntry in targets)
                {
                    if (!isCurrent() || TopLevel.GetTopLevel(this)?.Launcher is not { } launcher)
                        return;
                    if (selectedEntry.Entry.WebsiteUri is { } uri)
                        _ = await launcher.LaunchUriAsync(uri);
                }
            });
    }

    private void RefreshButton_OnClick(object? sender, RoutedEventArgs e) => RefreshRequested?.Invoke(sender, e);

    private void CancelSelectionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        var wasOpen = SelectionToolBar.IsOpen;
        WorkView.WorkListBox.UnselectAll();
        if (wasOpen)
        {
            // Clearing disables the focused overflow command and every following
            // action. Close the menu and keep keyboard focus on a live control.
            SelectionToolBar.IsOpen = false;
            SelectionToggleButton.Focus();
        }
    }

    private void WorkFilterAutoSuggestBox_OnSearchRequested(object? sender, WorkFilterSearchRequestedEventArgs e)
        => PerformSearch(e.Text, e.CaretIndex);

    private void PerformSearch(string? text, int caret)
    {
        if (DataContext is not IOperableViewViewModel viewModel)
            return;

        if (string.IsNullOrWhiteSpace(text))
        {
            viewModel.UserFilter = null;
            WorkFilterAutoSuggestBox.ClearSelection();
            WorkFilterAutoSuggestBox.RefreshCompletions();
            return;
        }

        var analysis = AnalyzeFilter(text, caret);
        WorkFilterAutoSuggestBox.RefreshCompletions(analysis);
        if (!analysis.IsSuccess || analysis.Query is not { } query)
        {
            if (analysis.Diagnostics.Count > 0)
            {
                WorkFilterAutoSuggestBox.HighlightDiagnostic(analysis.Diagnostics[0].Span);
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                    I18NManager.GetResource(FilterResources.FilterQueryError),
                    FormatDiagnosticMessage(analysis));
            }

            return;
        }

        viewModel.UserFilter = query.HasPredicates()
            ? IFilter<IWorkViewModel>.Create(o => o.Filter(query), false)
            : null;
        WorkFilterAutoSuggestBox.ClearSelection();
    }

    private FilterAnalysisResult AnalyzeFilter(string? text, int caret)
        => WorkFilterLanguage.Instance.Analyze(text, caret, GetFilterValueCompletions);

    private IReadOnlyList<FilterCompletionDefinition> GetFilterValueCompletions(FilterValueCompletionContext context)
    {
        if (DataContext is not IOperableViewViewModel { Source.Count: > 0 } viewModel)
            return [];

        EnsureFilterValueCompletions(viewModel.Source);
        return context.MatchSyntaxKey switch
        {
            WorkTagFilterSyntax.KeyConst => _tagValueCompletions,
            WorkAuthorFilterSyntax.KeyConst => _authorValueCompletions,
            _ => []
        };
    }

    private void EnsureFilterValueCompletions(IReadOnlyCollection<IWorkViewModel> source)
    {
        if (ReferenceEquals(_filterCompletionSource, source) && _filterCompletionSourceCount == source.Count)
            return;

        var tags = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase);
        var authors = new HashSet<IUser>();
        foreach (var work in source)
        {
            foreach (var author in work.Entry.Authors)
                _ = authors.Add(author);

            foreach (var tagGroup in work.Entry.Tags)
            {
                foreach (var tag in tagGroup)
                {
                    if (string.IsNullOrWhiteSpace(tag.Name))
                        continue;

                    if (tags.TryGetValue(tag.Name, out var description) && !string.IsNullOrWhiteSpace(description))
                        continue;

                    tags[tag.Name] = string.IsNullOrWhiteSpace(tag.TranslatedName) || string.Equals(tag.Name, tag.TranslatedName, StringComparison.OrdinalIgnoreCase)
                        ? null
                        : tag.TranslatedName;
                }
            }
        }

        _tagValueCompletions = [.. tags.OrderBy(pair => pair.Key, StringComparer.OrdinalIgnoreCase).Select(pair => new FilterCompletionDefinition($"tag:{pair.Key}", pair.Key, pair.Key, pair.Value))];
        _authorValueCompletions = [.. authors.OrderBy(a => a.Name, StringComparer.OrdinalIgnoreCase).Select(a => new FilterCompletionDefinition($"author:{a.Name}", a.Name, a.Name, (a as User)?.Account ?? (a as TokenUser)?.Account))];
        _filterCompletionSource = source;
        _filterCompletionSourceCount = source.Count;
    }

    private void ResetFilterValueCompletions()
    {
        _filterCompletionSource = null;
        _filterCompletionSourceCount = -1;
        _tagValueCompletions = [];
        _authorValueCompletions = [];
    }

    private static string FormatDiagnosticMessage(FilterAnalysisResult analysis)
    {
        var diagnostic = analysis.Diagnostics[0];
        var completionSuffix = analysis.Completions.Count > 0
            ? I18NManager.GetResource(
                FilterResources.Diagnostics.CompletionSuffixFormatted,
                string.Join(", ", analysis.Completions.Select(t => t.DisplayText).Distinct(StringComparer.OrdinalIgnoreCase).Take(6)))
            : "";
        return I18NManager.GetResource(
            FilterResources.Diagnostics.MessageWithPositionFormatted,
            FormatDiagnostic(diagnostic),
            diagnostic.Span.Start + 1,
            completionSuffix);
    }

    private static string FormatDiagnostic(FilterDiagnostic diagnostic)
    {
        var arguments = diagnostic.Arguments;
        return arguments.Count > 0
            ? I18NManager.GetResource(GetFilterDiagnosticResourceKey(diagnostic.Kind), [.. arguments])
            : I18NManager.GetResource(GetFilterDiagnosticResourceKey(diagnostic.Kind));
    }

    private static string GetFilterDiagnosticResourceKey(FilterDiagnosticKind kind) => FilterDiagnosticResourcePrefix + kind;

    public void ResetEngine(IAsyncEnumerable<IArtworkInfo> newEngine)
    {
        CancelAllBatches();
        WorkView.ResetEngine(newEngine);
    }

    /// <inheritdoc cref="WorkView.SetViewModel" />
    public void SetViewModel(IWorkViewViewModel viewModel)
    {
        WorkView.SetViewModel(viewModel);
    }

    public void SetSource(IReadOnlyCollection<IArtworkInfo> source, SimpleWorkType workType, bool needRefreshOnOpen = false)
    {
        WorkView.SetSource(source, workType, needRefreshOnOpen);
    }

    public static readonly FuncValueConverter<int, string> CancelSelectionButtonConverter = new(i => i > 0
        ? I18NManager.GetResource(WorkContainerResources.CancelSelectionButtonFormatted, i)
        : I18NManager.GetResource(WorkContainerResources.CancelSelectionButtonDefaultLabel));
}
