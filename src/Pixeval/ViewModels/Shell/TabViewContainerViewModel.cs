// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.ObjectModel;
using System.Threading;
using System.Threading.Tasks;
using AnimatedControls.Avalonia;
using Avalonia.Controls;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Pixeval.Pixiv;
using Pixeval.Config;
using Pixeval.Mako;

namespace Pixeval.ViewModels.Shell;

public partial class TabViewContainerViewModel : ViewModelBase, IDisposable
{
    protected override void OnLanguageChanged()
    {
        if (!_isDisposed)
        {
            _navigationConfiguration = NavigationYamlParser.ParseOrDefault(_navigationMenu.Text);
            foreach (var item in HeaderNavigationItems) item.RefreshLocalization();
            foreach (var item in FooterNavigationItems) item.RefreshLocalization();
        }
        base.OnLanguageChanged();
    }

    private readonly IUserSessionService _sessionService;
    private readonly MakoClient _makoClient;
    private readonly INavigationService _navigationService;
    private readonly NavigationMenuDocument _navigationMenu;
    private readonly IImageProviderService _images;
    private NavigationConfiguration? _navigationConfiguration;
    private CancellationTokenSource? _avatarLoadCancellationTokenSource;
    private CancellationTokenSource? _accountLifetime;
    private bool _isAiShowRequestPending;
    private bool _isDisposed;

    public ObservableCollection<NavigationMenuItem> HeaderNavigationItems { get; } = [];

    public ObservableCollection<NavigationMenuItem> FooterNavigationItems { get; } = [];

    [ObservableProperty]
    public partial bool CanCreateNewTab { get; private set; }

    public TabViewContainerViewModel(
        IUserSessionService sessionService,
        MakoClient makoClient,
        INavigationService navigationService,
        NavigationMenuDocument navigationMenu,
        IImageProviderService images)
    {
        _sessionService = sessionService;
        _makoClient = makoClient;
        _navigationService = navigationService;
        _navigationMenu = navigationMenu;
        _images = images;
        RebuildNavigation();
        OnUserRefreshed(_sessionService.CurrentUser);
        _sessionService.UserRefreshed += OnUserRefreshed;
    }

    public void RebuildNavigation()
    {
        _navigationConfiguration = NavigationYamlParser.ParseOrDefault(_navigationMenu.Text);
        HeaderNavigationItems.Clear();
        FooterNavigationItems.Clear();
        foreach (var item in _navigationConfiguration.HeaderItems)
            HeaderNavigationItems.Add(item);
        foreach (var item in _navigationConfiguration.FooterItems)
            FooterNavigationItems.Add(item);
        CanCreateNewTab = _navigationConfiguration.NewTabPage is not null;
    }

    [RelayCommand]
    public void OpenNavigationItem(Control? control) => _ = TryOpenNavigationItem(control, openNew: false);

    public bool TryOpenNavigationItem(Control? control, bool openNew)
    {
        if (control is not { DataContext: NavigationPageItem { PageType: { } type } })
            return false;

        if (!openNew && _navigationService.TrySelectExisting(type, control))
            return true;

        _navigationService.NavigateTo(type, null, false, control);
        return true;
    }

    [RelayCommand]
    public void CreateNewTab()
    {
        if (_navigationConfiguration?.NewTabPage is { PageType: { } type })
            _navigationService.NavigateTo(type);
    }

    [RelayCommand]
    public void OpenMyPage()
    {
        var myId = _sessionService.CurrentUserId;
        if (myId <= 0)
        {
            _navigationService.NavigateToLogin();
            return;
        }

        _navigationService.NavigateToUser(myId);
    }

    [RelayCommand]
    public void SwitchAccount()
    {
        _navigationService.NavigateToLogin();
    }

    private async void OnUserRefreshed(TokenUser? user)
    {
        if (_isDisposed)
            return;

        if (User?.Id != user?.Id)
        {
            _accountLifetime?.Cancel();
            _accountLifetime?.Dispose();
            _accountLifetime = user is null ? null : new();
            _isAiShowRequestPending = false;
        }
        var accountLifetime = _accountLifetime;
        // OAuth renewal also refreshes this profile. It must not cancel the
        // settings request that triggered renewal or race it with another GET.
        var refreshAiShow = !_isAiShowRequestPending;
        if (refreshAiShow)
            AiShowIdle = user is null;
        _avatarLoadCancellationTokenSource?.Cancel();
        _avatarLoadCancellationTokenSource?.Dispose();
        var cancellationTokenSource = new CancellationTokenSource();
        _avatarLoadCancellationTokenSource = cancellationTokenSource;
        User = user;
        IAnimatedBitmap? avatar = null;
        try
        {
            var avatarUrl = user?.ProfileImageUrls.Px50x50 ?? user?.ProfileImageUrls.Medium;
            if (!string.IsNullOrWhiteSpace(avatarUrl))
            {
                avatar = await _images.GetAnimatedBitmapAsync(
                    PlatformConstants.Pixiv,
                    avatarUrl,
                    token: cancellationTokenSource.Token);
            }
        }
        catch (OperationCanceledException)
        {
            return;
        }
        catch (Exception)
        {
            avatar = null;
        }

        if (_isDisposed || cancellationTokenSource.IsCancellationRequested)
        {
            avatar?.Dispose();
            return;
        }

        var previousAvatar = Avatar;
        Avatar = avatar;
        if (!ReferenceEquals(previousAvatar, avatar))
            previousAvatar?.Dispose();
        if (user is null)
        {
            RestrictedCache = false;
            RestrictedModeIdle = true;
            AiShowCache = false;
            AiShowIdle = true;
            return;
        }

        if (refreshAiShow && accountLifetime is not null)
            await RefreshAiShowAsync(accountLifetime);
    }

    public void Dispose()
    {
        GC.SuppressFinalize(this);
        if (_isDisposed)
            return;

        _isDisposed = true;
        _sessionService.UserRefreshed -= OnUserRefreshed;
        _avatarLoadCancellationTokenSource?.Cancel();
        _avatarLoadCancellationTokenSource?.Dispose();
        _avatarLoadCancellationTokenSource = null;
        _accountLifetime?.Cancel();
        _accountLifetime?.Dispose();
        _accountLifetime = null;
        Avatar?.Dispose();
        Avatar = null;
        User = null;
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IdText))]
    [NotifyPropertyChangedFor(nameof(Url))]
    [NotifyCanExecuteChangedFor(nameof(ToggleAiShowCommand))]
    public partial TokenUser? User { get; private set; }

    [ObservableProperty] public partial IAnimatedBitmap? Avatar { get; private set; }

    public string? IdText => User is { } u ? u.Id : null;

    public Uri? Url => User is { } u ? new Uri($"https://www.pixiv.net/users/{u.Id}") : null;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ToggleRestrictedModeCommand))]
    public partial bool RestrictedModeIdle { get; private set; } = true;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ToggleAiShowCommand))]
    public partial bool AiShowIdle { get; private set; } = true;

    [ObservableProperty]
    public partial bool RestrictedCache { get; private set; }

    [ObservableProperty] public partial bool AiShowCache { get; private set; }

    private bool CanToggleAiShow => !_isDisposed && User is not null && AiShowIdle;

    [RelayCommand(CanExecute = nameof(RestrictedModeIdle))]
    private Task ToggleRestrictedModeAsync() => ToggleRestrictedModeAsync(false);

    private async Task ToggleRestrictedModeAsync(bool skipPost)
    {
        if (!RestrictedModeIdle)
            return;
        RestrictedModeIdle = false;
        try
        {
            RestrictedCache = skipPost
                ? (await _makoClient.GetRestrictedModeSettingsAsync()).IsRestrictedModeEnabled
                : (await _makoClient.PostRestrictedModeSettingsAsync(!RestrictedCache)).IsRestrictedModeEnabled;
        }
        finally
        {
            RestrictedModeIdle = true;
        }
    }

    [RelayCommand(CanExecute = nameof(CanToggleAiShow), AllowConcurrentExecutions = true)]
    private async Task ToggleAiShowAsync()
    {
        if (!CanToggleAiShow || _accountLifetime is not { } generation
            || !IsCurrentAccount(generation))
            return;
        _isAiShowRequestPending = true;
        AiShowIdle = false;
        try
        {
            var aiShow = await _makoClient.PostAiShowSettingsAsync(!AiShowCache, generation.Token);
            if (IsCurrentAccount(generation))
                AiShowCache = aiShow.ShowAi;
        }
        finally
        {
            if (IsCurrentAccount(generation))
            {
                _isAiShowRequestPending = false;
                AiShowIdle = true;
            }
        }
    }

    private async Task RefreshAiShowAsync(CancellationTokenSource generation)
    {
        if (!IsCurrentAccount(generation))
            return;

        _isAiShowRequestPending = true;
        AiShowIdle = false;
        try
        {
            var aiShow = await _makoClient.GetAiShowSettingsAsync(generation.Token);
            if (IsCurrentAccount(generation))
                AiShowCache = aiShow.ShowAi;
        }
        catch (OperationCanceledException) when (generation.IsCancellationRequested)
        {
        }
        catch (MakoError)
        {
            // Keep the last setting when the optional account preference cannot be read.
        }
        finally
        {
            if (IsCurrentAccount(generation))
            {
                _isAiShowRequestPending = false;
                AiShowIdle = true;
            }
        }
    }

    private bool IsCurrentAccount(CancellationTokenSource generation) =>
        !_isDisposed
        && !generation.IsCancellationRequested
        && ReferenceEquals(_accountLifetime, generation);
}
