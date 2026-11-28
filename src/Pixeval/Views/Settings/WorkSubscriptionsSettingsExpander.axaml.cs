// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using AutoSettingsPage.Avalonia;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Pixeval.Pixiv;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.Controls;
using Pixeval.Pixiv;
using Pixeval.Localization;
using Pixeval.Config;
using Pixeval.Services.Background;
using Pixeval.Storage;
using Pixeval.Utilities;

namespace Pixeval.Views.Settings;

public partial class WorkSubscriptionsSettingsExpander : Expander, IEntryControl<WorkSubscriptionsSettingsEntry>
{
    public static readonly DirectProperty<WorkSubscriptionsSettingsExpander, bool> IsAddingProperty =
        AvaloniaProperty.RegisterDirect<WorkSubscriptionsSettingsExpander, bool>(nameof(IsAdding), control => control.IsAdding);

    public bool IsAdding
    {
        get;
        private set => SetAndRaise(IsAddingProperty, ref field, value);
    }

    private CancellationTokenSource? _addCancellationTokenSource;

    private CancellationTokenSource? _reloadCancellationTokenSource;

    private bool _isLoaded;
    private IWorkSubscriptionService? _observedService;

    public ObservableCollection<WorkSubscriptionRecord> Subscriptions { get; } = [];

    public WorkSubscriptionsSettingsEntry Entry
    {
        set
        {
            DataContext = value;
            if (_isLoaded) _ = ReloadAsync();
        }
    }

    public WorkSubscriptionsSettingsExpander()
    {
        InitializeComponent();
        UpdateWorkKindItems();
    }

    private IWorkSubscriptionService SubscriptionService =>
        this.GetRequiredUiService<IWorkSubscriptionService>();

    private static IReadOnlyList<SymbolComboBoxItem> BookmarkWorkKinds { get; } =
        [.. SymbolComboBoxItem.GetValues<WorkSubscriptionWorkKind>().Where(t => t.Value is WorkSubscriptionWorkKind.Illustration or WorkSubscriptionWorkKind.Novel)];

    private static IReadOnlyList<SymbolComboBoxItem> PostWorkKinds { get; } =
        [.. SymbolComboBoxItem.GetValues<WorkSubscriptionWorkKind>().Where(t => t.Value is WorkSubscriptionWorkKind.Illustration or WorkSubscriptionWorkKind.Manga or WorkSubscriptionWorkKind.Novel)];

    private static IReadOnlyList<SymbolComboBoxItem> SeriesWorkKinds => BookmarkWorkKinds;

    private async Task ReloadAsync()
    {
        _reloadCancellationTokenSource?.Cancel();
        _reloadCancellationTokenSource?.Dispose();
        _reloadCancellationTokenSource = new();
        var token = _reloadCancellationTokenSource.Token;
        Subscriptions.Clear();
        try
        {
            foreach (var entry in this.GetRequiredUiService<StorageEngine>().GetAllSubscriptions())
            {
                token.ThrowIfCancellationRequested();
                Subscriptions.Add(entry);
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception e)
        {
            this.GetRequiredUiService<FileLogger>()
                .LogError(nameof(ReloadAsync), e);
        }
    }

    private void AddButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => AddButton_OnClickedAsync(sender, e));

    private async Task AddButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (!_isLoaded || IsAdding)
            return;

        ErrorTextBlock.IsVisible = false;
        if (!long.TryParse(TargetIdTextBox.Text, out var targetId) || targetId <= 0)
        {
            ShowError(Strings.WorkSubscriptionsSettingsExpanderInvalidTargetId());
            return;
        }

        var subscriptionType = SubscriptionTypeComboBox.GetSelectedValue<WorkSubscriptionType>();
        if (WorkKindComboBox.SelectedValue is not WorkSubscriptionWorkKind workKind)
        {
            UpdateWorkKindItems();
            if (WorkKindComboBox.SelectedValue is not WorkSubscriptionWorkKind selectedWorkKind)
                return;

            workKind = selectedWorkKind;
        }

        var client = this.GetRequiredUiService<MakoClient>();
        var storage = this.GetRequiredUiService<StorageEngine>();
        var accountId = client.GetUser()?.Id;
        var input = TargetIdTextBox.Text;
        var source = new CancellationTokenSource();
        _addCancellationTokenSource = source;
        var token = source.Token;
        IsAdding = true;
        try
        {
            bool added;
            if (subscriptionType is WorkSubscriptionType.Series)
            {
                var simpleWorkType = workKind is WorkSubscriptionWorkKind.Novel
                    ? SimpleWorkKind.Novel
                    : SimpleWorkKind.Illustration;
                var query = await client.GetWorkSeriesAsync(simpleWorkType, targetId, token);
                var detail = query.Detail();
                var first = query.First()?.AsWorkEntry;
                if (!IsCurrent())
                    return;
                added = detail.Id == targetId && WorkSubscriptionHelper.TryAddOrUpdateSeries(targetId, workKind, storage, SubscriptionService, detail, first);
            }
            else
            {
                var user = (await client.GetUserDetailAsync(targetId, token)).UserEntity;
                if (!IsCurrent())
                    return;
                added = user.Id == targetId && WorkSubscriptionHelper.TryAddOrUpdateUser(user, subscriptionType, workKind, storage, SubscriptionService);
            }

            if (!added)
            {
                ShowError(Strings.WorkSubscriptionsSettingsExpanderAddFailed());
                return;
            }
            if (TargetIdTextBox.Text == input
                && SubscriptionTypeComboBox.GetSelectedValue<WorkSubscriptionType>() == subscriptionType
                && WorkKindComboBox.SelectedValue is WorkSubscriptionWorkKind currentKind && currentKind == workKind)
                TargetIdTextBox.Text = "";
            await ReloadAsync();
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception)
        {
            if (IsCurrent())
                ShowError(Strings.WorkSubscriptionsSettingsExpanderAddFailed());
        }
        finally
        {
            if (ReferenceEquals(_addCancellationTokenSource, source))
            {
                _addCancellationTokenSource = null;
                IsAdding = false;
            }
            source.Dispose();
        }

        bool IsCurrent() => _isLoaded && !token.IsCancellationRequested
            && ReferenceEquals(_addCancellationTokenSource, source)
            && !string.IsNullOrEmpty(accountId) && client.GetUser()?.Id == accountId;
    }

    private void CancelAdd()
    {
        var source = _addCancellationTokenSource;
        _addCancellationTokenSource = null;
        IsAdding = false;
        source?.Cancel();
        source?.Dispose();
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        CancelAdd();
        base.OnDataContextChanged(e);
    }

    private void EditorGrid_OnSizeChanged(object? sender, SizeChangedEventArgs e)
    {
        var compact = e.NewSize.Width < 680;
        EditorGrid.ColumnDefinitions = new ColumnDefinitions(compact ? "*,Auto" : "180,*,*,Auto");
        Grid.SetColumnSpan(TargetIdTextBox, compact ? 2 : 1);
        Grid.SetColumn(SubscriptionTypeComboBox, compact ? 0 : 1);
        Grid.SetRow(SubscriptionTypeComboBox, compact ? 1 : 0);
        Grid.SetColumnSpan(SubscriptionTypeComboBox, compact ? 2 : 1);
        Grid.SetColumn(WorkKindComboBox, compact ? 0 : 2);
        Grid.SetRow(WorkKindComboBox, compact ? 2 : 0);
        Grid.SetColumn(AddSubscriptionButton, compact ? 1 : 3);
        Grid.SetRow(AddSubscriptionButton, compact ? 2 : 0);
        Grid.SetColumnSpan(ErrorTextBlock, compact ? 2 : 4);
        Grid.SetColumnSpan(AddProgress, compact ? 2 : 4);
    }

    private void DeleteButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => DeleteButton_OnClickedAsync(sender, e));

    private async Task DeleteButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: WorkSubscriptionRecord item })
            return;

        _ = await SubscriptionService.TryRemoveAsync(item.HistoryEntryId);
        await ReloadAsync();
    }

    private void SyncAllButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        SubscriptionService.QueueSyncAll();
    }

    private void SyncSubscriptionButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: WorkSubscriptionRecord item })
            SubscriptionService.QueueSyncSubscription(item);
    }

    private void SubscriptionServiceOnSubscriptionUpdated(object? sender, WorkSubscriptionRecord subscription)
    {
        if (!_isLoaded)
            return;

        if (Dispatcher.UIThread.CheckAccess())
        {
            ApplySubscriptionUpdate(subscription);
            return;
        }

        Dispatcher.UIThread.Post(() =>
        {
            if (_isLoaded)
                ApplySubscriptionUpdate(subscription);
        });
    }

    private void ApplySubscriptionUpdate(WorkSubscriptionRecord subscription)
    {
        for (var i = 0; i < Subscriptions.Count; i++)
        {
            if (Subscriptions[i].HistoryEntryId != subscription.HistoryEntryId)
                continue;

            Subscriptions[i] = subscription;
            return;
        }
    }

    private void SubscriptionTypeComboBox_OnSelectionChanged(EntryFilterMenu sender, EventArgs e)
    {
        UpdateWorkKindItems();
    }

    private void UpdateWorkKindItems()
    {
        var items = SubscriptionTypeComboBox.GetSelectedValue<WorkSubscriptionType>() switch
        {
            WorkSubscriptionType.Bookmarks => BookmarkWorkKinds,
            WorkSubscriptionType.Posts => PostWorkKinds,
            WorkSubscriptionType.Series => SeriesWorkKinds,
            _ => throw new ArgumentOutOfRangeException()
        };
        WorkKindComboBox.ItemsSource = items;
        if (items is not [])
            WorkKindComboBox.SelectedValue = items[0].Value;
    }

    private void ShowError(string text)
    {
        ErrorTextBlock.Text = text;
        ErrorTextBlock.IsVisible = true;
    }

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _isLoaded = true;
        _observedService = SubscriptionService;
        _observedService.SubscriptionUpdated -= SubscriptionServiceOnSubscriptionUpdated;
        _observedService.SubscriptionUpdated += SubscriptionServiceOnSubscriptionUpdated;
        _ = ReloadAsync();
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _isLoaded = false;
        CancelAdd();
        if (_observedService is { } service)
            service.SubscriptionUpdated -= SubscriptionServiceOnSubscriptionUpdated;
        _observedService = null;
        _reloadCancellationTokenSource?.Cancel();
        _reloadCancellationTokenSource?.Dispose();
        _reloadCancellationTokenSource = null;
        base.OnUnloaded(e);
    }
}
