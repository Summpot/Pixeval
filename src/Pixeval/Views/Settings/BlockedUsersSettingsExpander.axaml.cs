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
using CommunityToolkit.Avalonia.Controls;
using Pixeval.Config;
using Pixeval.I18N;
using Pixeval.Mako;
using Pixeval.Services.Core;
using Pixeval.Storage;
using Pixeval.Utilities;

namespace Pixeval.Views.Settings;

public partial class BlockedUsersSettingsExpander : SettingsExpander, IEntryControl<BlockedUsersSettingsEntry>
{
    public static readonly DirectProperty<BlockedUsersSettingsExpander, bool> IsBusyProperty =
        AvaloniaProperty.RegisterDirect<BlockedUsersSettingsExpander, bool>(nameof(IsBusy), static control => control.IsBusy);

    private CancellationTokenSource? _reloadCancellationTokenSource;
    private CancellationTokenSource? _operationCancellationTokenSource;
    private bool _isBusy;
    private bool _isLoaded;
    private bool _needsReload;
    private int _lifetimeGeneration;

    public bool IsBusy
    {
        get => _isBusy;
        private set => SetAndRaise(IsBusyProperty, ref _isBusy, value);
    }

    public ObservableCollection<BlockedUserRecord> Users { get; } = [];

    public BlockedUsersSettingsEntry Entry
    {
        set
        {
            CancelOperations();
            HideError();
            DataContext = value;
            if (_isLoaded && this.GetUiService<StorageEngine>() is not null)
            {
                _needsReload = false;
                _ = ReloadAsync();
            }
            else
            {
                _needsReload = true;
            }
        }
    }

    public BlockedUsersSettingsExpander() => InitializeComponent();

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _isLoaded = true;
        if (_needsReload && DataContext is BlockedUsersSettingsEntry && this.GetUiService<StorageEngine>() is not null)
        {
            _needsReload = false;
            _ = ReloadAsync();
        }
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        CancelOperations();
        base.OnDataContextChanged(e);
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _isLoaded = false;
        _needsReload = true;
        CancelOperations();
        CancelReload();
        base.OnUnloaded(e);
    }

    private CancellationTokenSource BeginOperation()
    {
        CancelReload();
        var source = new CancellationTokenSource();
        _operationCancellationTokenSource = source;
        IsBusy = true;
        return source;
    }

    private void EndOperation(CancellationTokenSource source)
    {
        if (ReferenceEquals(_operationCancellationTokenSource, source))
        {
            _operationCancellationTokenSource = null;
            IsBusy = false;
            source.Dispose();
        }
    }

    private void CancelReload()
    {
        var source = Interlocked.Exchange(ref _reloadCancellationTokenSource, null);
        if (source is null)
            return;

        source.Cancel();
        source.Dispose();
    }

    private void CancelOperations()
    {
        ++_lifetimeGeneration;
        IsBusy = false;
        var source = Interlocked.Exchange(ref _operationCancellationTokenSource, null);
        if (source is null)
            return;

        source.Cancel();
        source.Dispose();
    }

    private void CancelOperationIfMatch(CancellationTokenSource source, int generation)
    {
        if (_lifetimeGeneration == generation && ReferenceEquals(_operationCancellationTokenSource, source))
            CancelOperations();
    }

    private async Task RunOperationAsync(Func<OperationContext, Task> action)
    {
        if (!_isLoaded || _isBusy || this.GetUiService<MakoClient>() is not { } client)
            return;

        HideError();
        var session = this.GetUiService<IUserSessionService>();
        var storage = this.GetRequiredUiService<StorageEngine>();
        var expectedAccountId = ResolveAccountId(session, client);
        var generation = _lifetimeGeneration;
        var source = BeginOperation();
        var context = new OperationContext(this, client, storage, session, expectedAccountId, generation, source, source.Token);

        void OnUserRefreshed(TokenUser? user)
        {
            var refreshedId = long.TryParse(user?.Id, out var id) ? id : 0;
            if (refreshedId != expectedAccountId)
            {
                context.InvalidateAccount();
                Dispatcher.UIThread.Post(() => CancelOperationIfMatch(source, generation));
            }
        }

        if (session is not null)
            session.UserRefreshed += OnUserRefreshed;
        try
        {
            await action(context);
        }
        finally
        {
            if (session is not null)
                session.UserRefreshed -= OnUserRefreshed;
            EndOperation(source);
        }
    }

    private static long ResolveAccountId(IUserSessionService? session, MakoClient client) =>
        session?.CurrentUserId ?? (long.TryParse(client.GetUser()?.Id, out var id) ? id : 0);

    private async Task ReloadAsync(CancellationToken operationToken = default)
    {
        CancelReload();
        var reloadSource = new CancellationTokenSource();
        _reloadCancellationTokenSource = reloadSource;
        using var linkedSource = operationToken.CanBeCanceled
            ? CancellationTokenSource.CreateLinkedTokenSource(reloadSource.Token, operationToken)
            : null;
        var token = (linkedSource ?? reloadSource).Token;

        var items = new List<BlockedUserRecord>();
        try
        {
            foreach (var entry in this.GetRequiredUiService<StorageEngine>().GetAllBlockedUsers())
            {
                token.ThrowIfCancellationRequested();
                if (!ReferenceEquals(_reloadCancellationTokenSource, reloadSource))
                    return;

                items.Add(entry);
            }

            if (token.IsCancellationRequested || !ReferenceEquals(_reloadCancellationTokenSource, reloadSource))
                return;

            Users.Clear();
            foreach (var item in items)
                Users.Add(item);
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception e)
        {
            this.GetUiService<FileLogger>()
                ?.LogError(nameof(ReloadAsync), e);
        }
        finally
        {
            if (ReferenceEquals(_reloadCancellationTokenSource, reloadSource))
            {
                _reloadCancellationTokenSource = null;
                reloadSource.Dispose();
            }
        }
    }

    private void AddButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => AddButton_OnClickedAsync(sender, e));

    private async Task AddButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (!_isLoaded || _isBusy || this.GetUiService<MakoClient>() is null)
            return;

        HideError();
        if (!long.TryParse(TargetIdTextBox.Text, out var userId) || userId <= 0)
        {
            ShowError(I18NManager.GetResource(BlockedUsersSettingsExpanderResources.InvalidUserId));
            return;
        }

        var inputText = TargetIdTextBox.Text;
        await RunOperationAsync(async context =>
        {
            try
            {
                var user = (await context.Client.GetUserFromIdAsync(userId, context.Token)).User;
                if (!context.IsCurrent)
                    return;

                if (user.Id <= 0)
                {
                    ShowError(I18NManager.GetResource(BlockedUsersSettingsExpanderResources.InvalidUserId));
                    return;
                }

                _ = context.Storage.AddOrUpdateBlockedUser(BlockedContentModelHelper.CreateBlockedUserRecord(user));
                if (TargetIdTextBox.Text == inputText)
                    TargetIdTextBox.Text = "";
                await ReloadAsync(context.Token);
            }
            catch (OperationCanceledException) when (context.Token.IsCancellationRequested)
            {
            }
            catch (Exception exception)
            {
                if (context.IsCurrent)
                    ShowError(exception.Message);
            }
        });
    }

    private void RefreshButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => RefreshButton_OnClickedAsync(sender, e));

    private async Task RefreshButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: BlockedUserRecord item })
            await RunOperationAsync(context => RefreshUserAsync(item, context));
    }

    private void RefreshAllButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => RefreshAllButton_OnClickedAsync(sender, e));

    private async Task RefreshAllButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (!_isLoaded || _isBusy || this.GetUiService<MakoClient>() is null)
            return;

        if (Users.Count is 0)
        {
            HideError();
            return;
        }

        await RunOperationAsync(async context =>
        {
            foreach (var item in Users.ToArray())
            {
                if (!context.IsCurrent)
                    break;

                await RefreshUserAsync(item, context);
            }
        });
    }

    private async Task RefreshUserAsync(BlockedUserRecord item, OperationContext context)
    {
        try
        {
            var user = (await context.Client.GetUserFromIdAsync(item.Id, context.Token)).User;
            if (!context.IsCurrent || user.Id <= 0)
                return;

            var entry = context.Storage.AddOrUpdateBlockedUser(BlockedContentModelHelper.CreateBlockedUserRecord(user));
            ReplaceUser(entry);
        }
        catch (OperationCanceledException) when (context.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (context.IsCurrent)
                ShowError(exception.Message);
        }
    }

    private void ReplaceUser(BlockedUserRecord entry)
    {
        for (var i = 0; i < Users.Count; i++)
        {
            if (Users[i].Id != entry.Id)
                continue;

            Users[i] = entry;
            return;
        }
    }

    private void DeleteButton_OnClicked(object? sender, RoutedEventArgs e) =>
        this.RunInteraction(() => DeleteButton_OnClickedAsync(sender, e));

    private async Task DeleteButton_OnClickedAsync(object? sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: BlockedUserRecord item })
            return;

        await RunOperationAsync(async context =>
        {
            _ = context.Storage.TryDeleteBlockedUser(item.Id);
            if (context.IsCurrent)
                await ReloadAsync(context.Token);
        });
    }

    private void ShowError(string text)
    {
        ErrorTextBlock.Text = text;
        ErrorTextBlock.IsVisible = true;
    }

    private void HideError() => ErrorTextBlock.IsVisible = false;

    private sealed class OperationContext(
        BlockedUsersSettingsExpander owner,
        MakoClient client,
        StorageEngine storage,
        IUserSessionService? session,
        long expectedAccountId,
        int generation,
        CancellationTokenSource source,
        CancellationToken token)
    {
        private int _accountInvalidated;

        public MakoClient Client { get; } = client;

        public StorageEngine Storage { get; } = storage;

        public CancellationToken Token { get; } = token;

        public bool IsCurrent =>
            owner._isLoaded
            && owner._lifetimeGeneration == generation
            && ReferenceEquals(owner._operationCancellationTokenSource, source)
            && !Token.IsCancellationRequested
            && Volatile.Read(ref _accountInvalidated) is 0
            && ReferenceEquals(owner.GetUiService<MakoClient>(), Client)
            && ResolveAccountId(session, Client) == expectedAccountId;

        public void InvalidateAccount() => _ = Interlocked.Exchange(ref _accountInvalidated, 1);
    }
}
