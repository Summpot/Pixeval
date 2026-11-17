// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;
using AutoSettingsPage;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Styling;
using Avalonia.Threading;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Services.Background;
using Pixeval.Utilities;

namespace Pixeval.ViewModels.Settings;

public partial class SettingsPageViewModel : ViewModelBase
{
    private readonly AppSettings _appSettings;
    private readonly ExtensionService _extensionService;
    private readonly DownloadManager _downloadManager;
    private readonly IServiceProvider _serviceProvider;
    private readonly INetworkRuntime _networkRuntime;
    private readonly INotificationService _notifications;
    private readonly IDialogService _dialogs;
    private readonly IStoragePickerService _storagePicker;
    private readonly INavigationService _navigation;
    private CancellationTokenSource? _lifetimeCts;
    private bool _viewAttached;
    private object? _activeResetOperation;
    private object? _activeExportOperation;
    private object? _activeImportOperation;
    private object? _activePurgeCacheOperation;
    private object? _activeReleaseNotesOperation;
    private object? _activeUpdateOperation;
    private Action? _onRestoreResetFocus;

    [ObservableProperty]
    public partial bool IsUpdateCheckPending { get; set; }

    [ObservableProperty]
    public partial bool IsPurgeCachePending { get; set; }

    internal Func<Task>? PurgeCacheAsyncHook { get; set; }

    /// <summary>
    /// Mode of the update status <see cref="InfoBar"/>.
    /// </summary>
    [ObservableProperty]
    public partial InfoBarMode UpdateStatusMode { get; set; } = InfoBarMode.Info;

    /// <summary>
    /// Text of the update status <see cref="InfoBar"/>.
    /// </summary>
    private Func<string> _updateStatus = static () => "";
    public string UpdateStatusText => _updateStatus();
    private void SetUpdateStatus(Func<string> message)
    {
        _updateStatus = message;
        OnPropertyChanged(nameof(UpdateStatusText));
    }

    public string CurrentVersion => AppInfo.AppVersion.CurrentVersionShortText;

    public DateTime LastCheckedUpdate
    {
        get => _appSettings.ApplicationSettings.LastCheckedUpdate;
        set => SetProperty(_appSettings.ApplicationSettings.LastCheckedUpdate, value, _appSettings.ApplicationSettings, (setting, v) => setting.LastCheckedUpdate = v);
    }

    public void RefreshLastCheckedUpdate() => OnPropertyChanged(nameof(LastCheckedUpdate));

    public AppSettings AppSettings => _appSettings;

    public IEnumerable<ISettingsGroup> Groups => LocalGroups.Concat(ExtensionGroups);

    public IReadOnlyList<ISettingsGroup> LocalGroups { get; }

    public IReadOnlyList<ExtensionSettingsGroup> ExtensionGroups => _extensionService.SettingsGroups;

    public SettingsPageViewModel(
        AppSettings appSettings,
        ExtensionService extensionService,
        DownloadManager downloadManager,
        IServiceProvider serviceProvider,
        INetworkRuntime networkRuntime,
        INotificationService notifications,
        IDialogService dialogs,
        IStoragePickerService storagePicker,
        INavigationService navigation)
    {
        _notifications = notifications;
        _dialogs = dialogs;
        _storagePicker = storagePicker;
        _navigation = navigation;
        _appSettings = appSettings;
        _extensionService = extensionService;
        _downloadManager = downloadManager;
        _serviceProvider = serviceProvider;
        _networkRuntime = networkRuntime;
        LocalGroups = BuildLocalGroups();
        RefreshUpdateStatus();
    }

    protected override void OnLanguageChanged()
    {
        SettingsLocalization.Refresh(LocalGroups);
        base.OnLanguageChanged();
    }

    private IReadOnlyList<ISettingsGroup> BuildLocalGroups()
    {
        LocalSettingsEntryHelper.Initialize();

        return SettingsBuilder.CreateGroupList(_appSettings)
            .NewGroup(t => t.ApplicationSettings, group => group
                .Language(t => t.CultureName, entry => entry.ValueChanged += AppLocalization.Instance.SetLanguage)
                .Enum(t => t.Theme,
                    entry => entry.ValueChanged += t => Application.Current?.RequestedThemeVariant = t switch
                    {
                        ApplicationTheme.Light => ThemeVariant.Light,
                        ApplicationTheme.Dark => ThemeVariant.Dark,
                        _ => ThemeVariant.Default
                    })
                .Font(t => t.AppFontFamily, entry => entry.ValueChanged += App.ApplyAppFontFamily)
                .MultiValuesWithSwitch(t => t.FileCache, t => t.LimitFileCacheSize,
                    entry => entry.Int(t => t.FileCacheSizeLimitInMegabytes, 1, 0x100000, 0x80,
                        t => t.ValueChanged += _value => _ = _serviceProvider.GetRequiredService<IImageProviderService>().EnforceCacheSizeLimitAsync()),
                    t => t.MainValue.ValueChanged += enabled =>
                    {
                        if (enabled)
                            _ = _serviceProvider.GetRequiredService<IImageProviderService>().EnforceCacheSizeLimitAsync();
                    })
                .MultiValues(t => t.HomePage, entries => entries
                    .Int(t => t.HomePageRows, 1, 12, 1)
                    .Int(t => t.HomePageColumns, 1, 12, 1)
                    .Bool(t => t.HideHomePageToolbar)
                    .Bool(t => t.HideHomePageCardTitle)))
            .NewGroup(t => t.NetworkSettings, group => group
                .Int(t => t.ApiRequestCooldown, 0, 5000, 100, entry => entry.ValueChanged += _ =>
                {
                    _networkRuntime.UpdateNetworkOptions();
                })
                .DomainFronting(t => t.PixivDomainFronting, t => t.EnablePixivDomainFronting, entry =>
                        entry.Enum(t => t.PixivDomainFrontingType)
                            .IPSet(t => t.PixivAppApiNameResolver)
                            .IPSet(t => t.PixivImageNameResolver)
                            .IPSet(t => t.PixivImageNameResolver2)
                            .IPSet(t => t.PixivOAuthNameResolver)
                            .IPSet(t => t.PixivAccountNameResolver)
                            .IPSet(t => t.PixivWebApiNameResolver),
                    entry => entry.MainValue.ValueChanged += t =>
                    {
                        _networkRuntime.AttachNameResolverHooks();
                        _downloadManager.UpdateNetworkOptions();
                        _networkRuntime.UpdateNetworkOptions();
                    })
                .DomainFronting(t => t.GitHubDomainFronting, t => t.EnableGitHubDomainFronting, entry => entry
                    .IPSet(t => t.GitHubNameResolver)
                    .IPSet(t => t.GitHubApiNameResolver)
                    .IPSet(t => t.GitHubAvatarNameResolver)
                    .IPSet(t => t.GitHubUserContentNameResolver)
                    .IPSet(t => t.GitHubAssetsNameResolver)
                    .IPSet(t => t.GitHubCodeloadNameResolver))
                .Proxy(entry => entry.ProxyChanged += t =>
                {
                    _downloadManager.UpdateNetworkOptions();
                    _networkRuntime.UpdateNetworkOptions();
                })
                .String(t => t.MirrorHost)
                .String(t => t.WebCookie))
            .NewGroup(t => t.BrowsingExperienceSettings, group => group
                .MultiValuesWithMainValue(t => t.ThumbnailLayout, t => t.ThumbnailLayoutType, entries => entries
                    .Int(t => t.IllustrationLinedFlowItemHeight, 50, 1000, 10)
                    .Int(t => t.IllustrationGridItemSize, 50, 1000, 10)
                    .Int(t => t.IllustrationGridLineSize, 50, 1000, 10)
                    .Int(t => t.IllustrationMasonryColumnWidth, 50, 1000, 10))
                .Enum(t => t.BrowseMode)
                .Enum(t => t.BrowseDirection)
                .MultiValues(t => t.AutoPlay, entries => entries
                    .Int(t => t.IllustrationViewerAutoPlayInterval, 1, 60, 1)
                    .Enum(t => t.IllustrationViewerAutoPlayMode)
                    .Enum(t => t.IllustrationViewerAutoPlayScope))
                .Enum(t => t.TargetFilter)
                .Collection(t => t.BlockedTags)
                .Collection(t => t.PinnedTags)
                .BlockedUsers(t => t.BlockedUsers)
                .Bool(t => t.OpenWorkInfoByDefault)
                .Bool(t => t.OpenUserInfoByDefault))
            .NewGroup(t => t.SearchSettings, group => group
                .String(t => t.SauceNaoApiKey)
                .Enum(t => t.DefaultSimpleWorkType)
                .MultiValues(t => t.RankOptions, entry =>
                    entry.Enum(
                            WorkTypeEnum.Illustration,
                            t => t.IllustrationRankOption,
                            SimpleWorkKind.Illustration)
                        .Enum(
                            WorkTypeEnum.Novel,
                            t => t.NovelRankOption,
                            SimpleWorkKind.Novel)))
            .NewGroup(t => t.DownloadSettings, group => group
                .Bool(t => t.OverwriteDownloadedFile, entry => entry.ValueChanged += _ => PushDownloadPolicy())
                .Int(t => t.MaxDownloadTaskConcurrencyLevel, 1, Environment.ProcessorCount, 1,
                    entry => entry.ValueChanged += t => _downloadManager.ConcurrencyDegree = t)
                .DownloadMacro(t => t.DownloadPathMacro)
                .MultiValues(t => t.DownloadFormats, entry =>
                    entry.IllustrationDownloadFormat(_extensionService, format => format.ValueChanged += _ => PushDownloadPolicy())
                        .UgoiraDownloadFormat(_extensionService, format => format.ValueChanged += _ => PushDownloadPolicy())
                        .NovelDownloadFormat(_extensionService, format => format.ValueChanged += _ => PushDownloadPolicy()))
                .Bool(t => t.EnableSubscriptionDaemon, entry => entry.ValueChanged += enabled =>
                {
                    if (_serviceProvider.GetService<IWorkSubscriptionService>() is { } subService)
                    {
                        if (enabled)
                            subService.StartDaemon((ulong)Math.Max(1, _appSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes) * 60);
                        else
                            subService.StopDaemon();
                    }
                })
                .Int(t => t.SubscriptionDaemonIntervalMinutes, 1, 1440, 5, entry => entry.ValueChanged += minutes =>
                {
                    if (_serviceProvider.GetService<IWorkSubscriptionService>() is { } subService)
                    {
                        subService.SetDaemonInterval((ulong)Math.Max(1, minutes) * 60);
                    }
                })
                .WorkSubscriptions(t => t.WorkSubscriptions))
#if PIXEVAL_MCP
            .NewGroup(t => t.McpSettings, group => group
                .Bool(t => t.EnableServer, entry => entry.ValueChanged += value =>
                {
                    _ = ApplyMcpSettingsAsync();
                })
                .Int(t => t.Port, 1, 65535, 1, entry => entry.ValueChanged += value =>
                {
                    _ = ApplyMcpSettingsAsync();
                })
                .Bool(t => t.EnableWriteTools)
                .Int(t => t.MaxBinaryResourceMegabytes, 1, McpSettingsGroup.MaxBinaryResourceMegabytesLimit, 1))
#endif
            .Build();
    }

    internal void AttachViewLifetime(Action? onRestoreResetFocus)
    {
        CancelAndDisposeLifetime();
        _lifetimeCts = new CancellationTokenSource();
        _viewAttached = true;
        _onRestoreResetFocus = onRestoreResetFocus;
        IsUpdateCheckPending = false;
        IsPurgeCachePending = false;
        RefreshUpdateStatus();
    }

    internal void DetachViewLifetime()
    {
        _viewAttached = false;
        _onRestoreResetFocus = null;
        CancelAndDisposeLifetime();
        _activeResetOperation = null;
        _activeExportOperation = null;
        _activeImportOperation = null;
        _activePurgeCacheOperation = null;
        _activeReleaseNotesOperation = null;
        _activeUpdateOperation = null;
        IsUpdateCheckPending = false;
        IsPurgeCachePending = false;
    }

    private ViewLifetime? CaptureLifetime() =>
        _viewAttached
            ? _lifetimeCts is { IsCancellationRequested: false } cts
                ? new ViewLifetime(cts, cts.Token)
                : null
            : new ViewLifetime(null, CancellationToken.None);

    private bool IsCurrentLifetime(ViewLifetime lifetime) =>
        lifetime.Source is null
            ? !_viewAttached && !lifetime.Token.IsCancellationRequested
            : _viewAttached && ReferenceEquals(_lifetimeCts, lifetime.Source) && !lifetime.Token.IsCancellationRequested;

    private void CancelAndDisposeLifetime()
    {
        if (_lifetimeCts is not { } cts)
            return;

        _lifetimeCts = null;
        cts.Cancel();
        cts.Dispose();
    }

    public void RefreshUpdateStatus()
    {
        RefreshLastCheckedUpdate();
        var updateState = AppInfo.AppVersion.UpdateState;
        var (mode, resource) = updateState switch
        {
            UpdateState.UpToDate => (InfoBarMode.Success, nameof(Strings.SettingsMainViewIsUpToDate)),
            UpdateState.MajorUpdate => (InfoBarMode.Warning, nameof(Strings.SettingsMainViewUpdateAvailableMajor)),
            UpdateState.MinorUpdate => (InfoBarMode.Warning, nameof(Strings.SettingsMainViewUpdateAvailableMinor)),
            UpdateState.BuildUpdate => (InfoBarMode.Warning, nameof(Strings.SettingsMainViewUpdateAvailableBuild)),
            UpdateState.Insider => (InfoBarMode.Info, nameof(Strings.SettingsMainViewIsInsider)),
            UpdateState.Unknown => (InfoBarMode.Info, nameof(Strings.SettingsMainViewUpdateAvailableUnknown)),
            _ => throw new ArgumentOutOfRangeException(nameof(updateState), updateState, null)
        };
        UpdateStatusMode = mode;
        SetUpdateStatus(() => Strings.GetString(resource));
    }

    [RelayCommand]
    private void SwitchAccount()
    {
        if (_viewAttached && _lifetimeCts is not { IsCancellationRequested: false })
            return;
        _navigation.NavigateToLogin();
    }

    [RelayCommand]
    private async Task ResetDefaultSettingsAsync()
    {
        if (_activeResetOperation is not null || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeResetOperation = operation;
        var restoreFocus = false;
        try
        {
            var result = await _dialogs.CreateOkCancelAsync(
                Strings.SettingsMainViewResetSettingConfirmationDialogTitle(),
                Strings.SettingsMainViewResetSettingConfirmationDialogContent(),
                lifetime.Token);
            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeResetOperation, operation))
                return;

            if (result is not ContentDialogResult.Primary)
            {
                restoreFocus = true;
                return;
            }

            var settings = new AppSettings();
            _serviceProvider.GetRequiredService<NavigationMenuDocument>().Text = NavigationMenuYaml.DefaultYaml;
            _serviceProvider.GetRequiredService<HomePageCardSession>().Reset();
            foreach (var localGroup in LocalGroups)
                foreach (var settingsEntry in localGroup)
                    settingsEntry.LocalValueReset(settings);
            foreach (var extensionGroup in ExtensionGroups)
                foreach (var settingsEntry in extensionGroup)
                    settingsEntry.ValueReset();

            _navigation.ReloadNavigation();
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        finally
        {
            if (ReferenceEquals(_activeResetOperation, operation))
            {
                _activeResetOperation = null;
                if (restoreFocus && IsCurrentLifetime(lifetime))
                    _onRestoreResetFocus?.Invoke();
            }
        }
    }

    [RelayCommand]
    private async Task ShowReleaseNotesAsync()
    {
        if (_activeReleaseNotesOperation is not null || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeReleaseNotesOperation = operation;
        using var dialogCts = CancellationTokenSource.CreateLinkedTokenSource(lifetime.Token);
        var dialog = new ContentDialog
        {
            Title = Strings.SettingsMainViewReleaseNoteDialogTitle(),
            Content = new ProgressBar
            {
                IsIndeterminate = true
            },
            PrimaryButtonText = Strings.ContentDialogOkButtonContent(),
            DefaultButton = ContentDialogButton.Primary
        };

        try
        {
            _ = PopulateReleaseNotesAsync(dialog, lifetime, operation, dialogCts.Token);
            _ = await _dialogs.ShowContentDialogAsync(dialog, lifetime.Token);
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        finally
        {
            dialogCts.Cancel();
            if (ReferenceEquals(_activeReleaseNotesOperation, operation))
                _activeReleaseNotesOperation = null;
        }
    }

    private async Task PopulateReleaseNotesAsync(
        ContentDialog dialog,
        ViewLifetime lifetime,
        object operation,
        CancellationToken dialogToken)
    {
        try
        {
            var control = await Views.Settings.SettingsPage.GetReleaseNotesAsync(dialogToken);
            if (dialogToken.IsCancellationRequested
                || !IsCurrentLifetime(lifetime)
                || !ReferenceEquals(_activeReleaseNotesOperation, operation))
                return;

            RefreshUpdateStatus();
            dialog.Title = Views.Settings.SettingsPage.ReleaseTitle;
            dialog.Content = control;
        }
        catch (OperationCanceledException) when (dialogToken.IsCancellationRequested)
        {
        }
        catch
        {
            if (!dialogToken.IsCancellationRequested
                && IsCurrentLifetime(lifetime)
                && ReferenceEquals(_activeReleaseNotesOperation, operation))
            {
                dialog.Title = Views.Settings.SettingsPage.ReleaseTitle;
                dialog.Content = Views.Settings.SettingsPage.CreateReleaseNotes(null);
            }
        }
    }

    [RelayCommand]
    private async Task CheckForUpdateAsync()
    {
        if (_activeUpdateOperation is not null || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeUpdateOperation = operation;
        IsUpdateCheckPending = true;
        UpdateStatusMode = InfoBarMode.Info;
        SetUpdateStatus(() => Strings.SettingsMainViewCheckingForUpdate());
        var downloadCompleted = false;
        try
        {
            await AppInfo.AppVersion.CheckForUpdateAsync(lifetime.Token);
            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeUpdateOperation, operation))
                return;

            RefreshUpdateStatus();

            if (AppInfo.AppVersion is not { UpdateAvailable: true, NewestAppReleaseModel: { } release })
                return;

            if (!AppInfo.AppVersion.UsesVelopack)
            {
                _ = await _dialogs.ShowContentDialogAsync(new()
                {
                    Title = Views.Settings.SettingsPage.GetReleaseTitle(release.Version),
                    Content = Views.Settings.SettingsPage.CreateReleaseNotes(release),
                    PrimaryButtonText = Strings.ContentDialogOkButtonContent(),
                    DefaultButton = ContentDialogButton.Primary
                }, lifetime.Token);
                return;
            }

            ReportUpdateProgress(0);
            try
            {
                IProgress<int> progress = new Progress<int>(value =>
                {
                    if (Volatile.Read(ref downloadCompleted)
                        || lifetime.Token.IsCancellationRequested
                        || !ReferenceEquals(Volatile.Read(ref _activeUpdateOperation), operation))
                        return;

                    Dispatcher.UIThread.Post(() =>
                    {
                        if (Volatile.Read(ref downloadCompleted)
                            || !IsCurrentLifetime(lifetime)
                            || !ReferenceEquals(_activeUpdateOperation, operation))
                            return;

                        ReportUpdateProgress(value);
                    });
                });
                var downloaded = await AppInfo.AppVersion.DownloadUpdateAsync(progress.Report, lifetime.Token);
                Volatile.Write(ref downloadCompleted, true);
                if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeUpdateOperation, operation))
                    return;

                if (!downloaded)
                {
                    RefreshUpdateStatus();
                    return;
                }
            }
            catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
            {
                Volatile.Write(ref downloadCompleted, true);
                return;
            }
            catch (Exception exception)
            {
                Volatile.Write(ref downloadCompleted, true);
                if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeUpdateOperation, operation))
                    return;

                UpdateStatusMode = InfoBarMode.Error;
                SetUpdateStatus(() => Strings.SettingsMainViewUpdateDownloadFailed());
                _notifications.ShowError(
                    Strings.SettingsMainViewUpdateDownloadFailed(),
                    exception.Message);
                return;
            }

            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeUpdateOperation, operation))
                return;

            var readyVersion = AppInfo.AppVersion.PendingUpdateVersion?.ToString() ?? release.Version;
            var readyMessage = Strings.SettingsMainViewUpdateDownloadReadyFormatted(version: readyVersion);
            UpdateStatusMode = InfoBarMode.Success;
            SetUpdateStatus(() => Strings.SettingsMainViewUpdateDownloadReadyFormatted(version: readyVersion));
            _notifications.ShowSuccess(readyMessage);
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        finally
        {
            Volatile.Write(ref downloadCompleted, true);
            if (ReferenceEquals(_activeUpdateOperation, operation))
            {
                _activeUpdateOperation = null;
                IsUpdateCheckPending = false;
            }
        }
    }

    private void ReportUpdateProgress(int value)
    {
        UpdateStatusMode = InfoBarMode.Info;
        SetUpdateStatus(() => Strings.SettingsMainViewUpdateDownloadProgressFormatted(progress: value));
    }

    [RelayCommand]
    private async Task ExportSettingsAsync()
    {
        if (_activeExportOperation is not null || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeExportOperation = operation;
        try
        {
            using var file = await _storagePicker.SaveFileAsync(new()
            {
                FileTypeChoices =
                [
                    new("YAML")
                    {
                        Patterns = ["*.yaml"],
                        MimeTypes = ["text/yaml", "application/x-yaml"]
                    }
                ],
                DefaultExtension = "yaml",
                SuggestedFileName = "settings"
            });
            if (file is null || !IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeExportOperation, operation))
                return;

            await using (var stream = await file.OpenWriteAsync())
            {
                if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeExportOperation, operation))
                    return;

                if (stream.CanSeek)
                {
                    stream.Position = 0;
                    stream.SetLength(0);
                }

                var json = JsonSerializer.Serialize(_appSettings, SettingsSerializerContext.Default.AppSettings);
                var yaml = PixevalConfigMethods.JsonToYaml(json);
                await using var writer = new StreamWriter(stream);
                await writer.WriteAsync(yaml.AsMemory(), lifetime.Token);
                await writer.FlushAsync(lifetime.Token);
            }

            if (IsCurrentLifetime(lifetime) && ReferenceEquals(_activeExportOperation, operation))
                _notifications.ShowSuccess(Strings.SettingsMainViewExportSettingsSuccess());
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (IsCurrentLifetime(lifetime) && ReferenceEquals(_activeExportOperation, operation))
                _notifications.ShowError(exception.Message, exception.StackTrace);
        }
        finally
        {
            if (ReferenceEquals(_activeExportOperation, operation))
                _activeExportOperation = null;
        }
    }

    [RelayCommand]
    private async Task ImportSettingsAsync()
    {
        if (_activeImportOperation is not null || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeImportOperation = operation;
        try
        {
            var files = await _storagePicker.OpenFilesAsync(new()
            {
                FileTypeFilter = [new("YAML") { Patterns = ["*.yaml"] }],
                AllowMultiple = false
            });
            if (files is not [{ } pickedFile])
            {
                foreach (var extra in files)
                    extra.Dispose();
                return;
            }

            using var file = pickedFile;
            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeImportOperation, operation))
                return;

            AppSettings? appSettings;
            await using (var stream = await file.OpenReadAsync())
            {
                if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeImportOperation, operation))
                    return;

                using var reader = new StreamReader(stream);
                var rawYaml = await reader.ReadToEndAsync(lifetime.Token);
                if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeImportOperation, operation))
                    return;

                var json = PixevalConfigMethods.YamlToJson(rawYaml);
                appSettings = JsonSerializer.Deserialize(json, SettingsSerializerContext.Default.AppSettings);
            }

            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeImportOperation, operation))
                return;

            if (appSettings is null)
            {
                _notifications.ShowError(Strings.MiscExceptionEncountered(), file.Name);
                return;
            }

            foreach (var localGroup in LocalGroups)
                foreach (var settingsEntry in localGroup)
                    settingsEntry.LocalValueReset(appSettings);
            _notifications.ShowSuccess(Strings.SettingsMainViewImportSettingsSuccess(), file.Name);
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (IsCurrentLifetime(lifetime) && ReferenceEquals(_activeImportOperation, operation))
                _notifications.ShowError(exception.Message, exception.StackTrace);
        }
        finally
        {
            if (ReferenceEquals(_activeImportOperation, operation))
                _activeImportOperation = null;
        }
    }

    [RelayCommand]
    private async Task ClearDataAsync(ClearDataKind kind)
    {
        if (kind is ClearDataKind.FileCache)
        {
            if (_activePurgeCacheOperation is not null || CaptureLifetime() is not { } lifetime)
                return;

            var operation = new object();
            _activePurgeCacheOperation = operation;
            IsPurgeCachePending = true;
            try
            {
                await (PurgeCacheAsyncHook is { } hook
                    ? hook()
                    : _serviceProvider.GetRequiredService<IImageProviderService>().PurgeCacheAsync());
                if (IsCurrentLifetime(lifetime) && ReferenceEquals(_activePurgeCacheOperation, operation))
                    _notifications.ShowSuccess(Strings.EnumClearDataKindFileCache());
            }
            catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
            {
            }
            finally
            {
                if (ReferenceEquals(_activePurgeCacheOperation, operation))
                {
                    _activePurgeCacheOperation = null;
                    IsPurgeCachePending = false;
                }
            }
            return;
        }

        if (_viewAttached && CaptureLifetime() is null)
            return;

        switch (kind)
        {
            case ClearDataKind.SearchHistory:
                _serviceProvider.GetRequiredService<SearchHistorySession>().Clear();
                break;
            case ClearDataKind.BrowseHistory:
                _serviceProvider.GetRequiredService<StorageEngine>().HistoryRepository.Clear();
                break;
            case ClearDataKind.DownloadHistory:
                var storage = _serviceProvider.GetRequiredService<StorageEngine>();
                _downloadManager.ClearTasks();
                storage.DownloadRepository.ClearDownloadHistory();
                storage.DownloadRepository.ClearSubscriptionDownloadHistory();
                break;
            default:
                throw new ArgumentOutOfRangeException(nameof(kind), kind, null);
        }

        _notifications.ShowSuccess(Strings.GetString(kind switch
        {
            ClearDataKind.BrowseHistory => nameof(Strings.EnumClearDataKindBrowseHistory),
            ClearDataKind.SearchHistory => nameof(Strings.EnumClearDataKindSearchHistory),
            _ => nameof(Strings.EnumClearDataKindDownloadHistory)
        }));
    }

    /// <summary>
    /// Persists extension settings and the application settings file, then reports success.
    /// </summary>
    public void SaveSettings()
    {
        foreach (var extensionGroup in ExtensionGroups)
            foreach (var settingsEntry in extensionGroup)
                settingsEntry.ValueSaving(extensionGroup.Model.Values);

        AppInfo.SaveSettings(
            _appSettings,
            _serviceProvider.GetService<HomePageCardSession>()?.Cards,
            _serviceProvider.GetService<NavigationMenuDocument>()?.Text);
        _notifications.ShowSuccess(Strings.SettingsMainViewSettingsSaved());
    }

    private void PushDownloadPolicy() =>
        _downloadManager.SetDownloadPolicy(AppViewModel.CreateDownloadPolicy(_appSettings));

#if PIXEVAL_MCP
    private async Task ApplyMcpSettingsAsync()
    {
        try
        {
            if (_serviceProvider.GetService<IPixevalMcpService>() is { } service)
                await service.ApplySettingsAsync();
        }
        catch (Exception e)
        {
            _serviceProvider.GetService<FileLogger>()?
                .LogError("Failed to apply Pixeval MCP settings", e);
        }
    }
#endif

    private sealed record ViewLifetime(CancellationTokenSource? Source, CancellationToken Token);
}
