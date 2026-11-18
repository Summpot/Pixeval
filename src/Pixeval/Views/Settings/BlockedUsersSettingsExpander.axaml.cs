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
using Mako;
using Mako.Model;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.I18N;
using Pixeval.Models.Database.Managers;
using Pixeval.Models.Settings.Entries;
using Pixeval.Utilities;
using Pixeval.ViewModels.Settings;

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

    public ObservableCollection<BlockedUserItemViewModel> Users { get; } = [];

    public BlockedUsersSettingsEntry Entry
    {
        set
        {
            CancelOperations();
            HideError();
            DataContext = value;
            if (App.AppViewModel is not null)
            {
                _needsReload = false;
                _ = ReloadAsync();
            }
        }
    }

    public BlockedUsersSettingsExpander() => InitializeComponent();

    private static BlockedUserPersistentManager UserManager =>
        App.AppViewModel.AppServiceProvider.GetRequiredService<BlockedUserPersistentManager>();

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _isLoaded = true;
        if (_needsReload && DataContext is BlockedUsersSettingsEntry && App.AppViewModel is not null)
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
        if (!_isLoaded || _isBusy || App.AppViewModel is null)
            return;

        HideError();
        var client = App.AppViewModel.MakoClient;
        var expectedAccountId = client.Me?.Id;
        var generation = _lifetimeGeneration;
        var source = BeginOperation();
        var context = new OperationContext(this, client, expectedAccountId, generation, source, source.Token);

        void OnTokenRefreshed(MakoClient senderClient, TokenResponse? response)
        {
            if (response?.User.Id != expectedAccountId)
            {
                context.InvalidateAccount();
                Dispatcher.UIThread.Post(() => CancelOperationIfMatch(source, generation));
            }
        }

        client.TokenRefreshed += OnTokenRefreshed;
        try
        {
            await action(context);
        }
        finally
        {
            client.TokenRefreshed -= OnTokenRefreshed;
            EndOperation(source);
        }
    }

    private async Task ReloadAsync(CancellationToken operationToken = default)
    {
        CancelReload();
        var reloadSource = new CancellationTokenSource();
        _reloadCancellationTokenSource = reloadSource;
        using var linkedSource = operationToken.CanBeCanceled
            ? CancellationTokenSource.CreateLinkedTokenSource(reloadSource.Token, operationToken)
            : null;
        var token = (linkedSource ?? reloadSource).Token;

        var items = new List<BlockedUserItemViewModel>();
        try
        {
            await foreach (var entry in UserManager.StreamEntriesAsync(token: token))
            {
                token.ThrowIfCancellationRequested();
                if (!ReferenceEquals(_reloadCancellationTokenSource, reloadSource))
                    return;

                items.Add(new(entry));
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
            App.AppViewModel?.AppServiceProvider.GetRequiredService<FileLogger>()
                .LogError(nameof(ReloadAsync), e);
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

    private async void AddButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (!_isLoaded || _isBusy || App.AppViewModel is null)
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
                var user = (await context.Client.GetUserFromIdAsync(userId, context.Token)).UserEntity;
                if (!context.IsCurrent)
                    return;

                if (user.Id <= 0)
                {
                    ShowError(I18NManager.GetResource(BlockedUsersSettingsExpanderResources.InvalidUserId));
                    return;
                }

                _ = UserManager.Upsert(BlockedContentModelHelper.CreateBlockedUserEntry(user));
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

    private async void RefreshButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: BlockedUserItemViewModel item })
            await RunOperationAsync(context => RefreshUserAsync(item, context));
    }

    private async void RefreshAllButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (!_isLoaded || _isBusy || App.AppViewModel is null)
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

    private async Task RefreshUserAsync(BlockedUserItemViewModel item, OperationContext context)
    {
        try
        {
            var user = (await context.Client.GetUserFromIdAsync(item.Entry.Id, context.Token)).UserEntity;
            if (!context.IsCurrent || user.Id <= 0)
                return;

            var entry = UserManager.Upsert(BlockedContentModelHelper.CreateBlockedUserEntry(user));
            item.UpdateUser(entry);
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

    private async void DeleteButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: BlockedUserItemViewModel item })
            return;

        await RunOperationAsync(async context =>
        {
            _ = UserManager.TryDeleteByUserId(item.Entry.Id);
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
        long? expectedAccountId,
        int generation,
        CancellationTokenSource source,
        CancellationToken token)
    {
        private int _accountInvalidated;

        public MakoClient Client { get; } = client;

        public CancellationToken Token { get; } = token;

        public bool IsCurrent =>
            owner._isLoaded
            && owner._lifetimeGeneration == generation
            && ReferenceEquals(owner._operationCancellationTokenSource, source)
            && !Token.IsCancellationRequested
            && Volatile.Read(ref _accountInvalidated) is 0
            && ReferenceEquals(App.AppViewModel?.MakoClient, Client)
            && Client.Me?.Id == expectedAccountId;

        public void InvalidateAccount() => _ = Interlocked.Exchange(ref _accountInvalidated, 1);
    }
}
