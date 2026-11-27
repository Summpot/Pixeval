// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using AutoSettingsPage.Models;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Threading;
using CommunityToolkit.Avalonia.Controls;
using Pixeval.AppManagement;
using Pixeval.AppManagement.Settings;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Models.Options;
using Pixeval.Models.Settings;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.Views.Login;
using Pixeval.Views.ViewContainers;
using SharpYaml;

namespace Pixeval.Views.Settings;

public partial class SettingsMainView : ContentPage
{
    private CancellationTokenSource? _lifetimeCts;
    private object? _activeResetOperation;
    private object? _activeExportOperation;
    private object? _activeImportOperation;
    private object? _activePurgeCacheOperation;
    private object? _activeReleaseNotesOperation;
    private object? _activeUpdateOperation;
    private bool _isNavigating;
    private bool _isConfirmingBrowseHistoryClear;

    internal Func<CancellationToken, Task<bool>>? PurgeCacheAsyncHook { get; set; }

    public SettingsMainView()
    {
        InitializeComponent();
        AddHandler(KeyDownEvent, OnSettingsCardKeyDown);
        RefreshUpdateStatus();
    }

    /// <inheritdoc />
    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        CancelAndDisposeLifetime();
        _lifetimeCts = new CancellationTokenSource();
        _isNavigating = false;
        DeleteFileCacheCard.IsEnabled = true;
        CheckForUpdateButton.IsEnabled = true;
        RefreshUpdateStatus();
    }

    /// <inheritdoc />
    protected override void OnUnloaded(RoutedEventArgs e)
    {
        CancelAndDisposeLifetime();
        _activeResetOperation = null;
        _activeExportOperation = null;
        _activeImportOperation = null;
        _activePurgeCacheOperation = null;
        _activeReleaseNotesOperation = null;
        _activeUpdateOperation = null;
        _isConfirmingBrowseHistoryClear = false;
        _isNavigating = false;
        base.OnUnloaded(e);
    }

    /// <inheritdoc />
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Classes.Set("narrow", e.NewSize.Width <= 480);
    }

    private void OnSettingsCardKeyDown(object? sender, KeyEventArgs e)
    {
        if (!e.Handled
            && e.KeyModifiers is KeyModifiers.None
            && e.Key is Key.Enter or Key.Space
            && e.Source is SettingsCard { IsClickEnabled: true, IsEffectivelyEnabled: true } card)
        {
            e.Handled = true;
            card.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, card));
        }
    }

    private ViewLifetime? CaptureLifetime()
    {
        if (!IsLoaded || _lifetimeCts is not { } cts || cts.IsCancellationRequested)
            return null;

        return new ViewLifetime(cts, cts.Token);
    }

    private bool IsCurrentLifetime(ViewLifetime lifetime) =>
        IsLoaded && ReferenceEquals(_lifetimeCts, lifetime.Source) && !lifetime.Token.IsCancellationRequested;

    private void CancelAndDisposeLifetime()
    {
        if (_lifetimeCts is not { } cts)
            return;

        _lifetimeCts = null;
        cts.Cancel();
        cts.Dispose();
    }

    private async void SettingsCard_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is Control { DataContext: ISettingsGroup group })
            await PushSubPageAsync(() => new SettingsSubView(group));
    }

    private async Task PushSubPageAsync(Func<Page> createPage)
    {
        if (_isNavigating
            || !IsLoaded
            || !IsInNavigationPage
            || Parent is not NavigationPage frame
            || CaptureLifetime() is not { } lifetime)
            return;

        _isNavigating = true;
        try
        {
            await frame.PushAsync(createPage());
        }
        finally
        {
            if (IsCurrentLifetime(lifetime))
                _isNavigating = false;
        }
    }

    private void SwitchAccountButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (!IsLoaded)
            return;

        TopLevel.GetTopLevel(this)?.ViewContainer?.NavigateTo(new LoginPage());
    }

    private async void ResetDefaultSettings_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activeResetOperation is not null
            || DataContext is not SettingsPageViewModel vm
            || CaptureLifetime() is not { } lifetime
            || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        var operation = new object();
        _activeResetOperation = operation;
        var restoreFocus = false;
        try
        {
            var result = await viewContainer.CreateOkCancelAsync(
                I18NManager.GetResource(SettingsMainViewResources.ResetSettingConfirmationDialogTitle),
                I18NManager.GetResource(SettingsMainViewResources.ResetSettingConfirmationDialogContent),
                lifetime.Token);
            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeResetOperation, operation))
                return;

            if (result is not ContentDialogResult.Primary)
            {
                restoreFocus = true;
                return;
            }

            var settings = new AppSettings();
            App.AppViewModel.NavigationMenuYamlText = NavigationMenuYaml.DefaultYaml;
            App.AppViewModel.ResetHomePageCards();
            foreach (var localGroup in vm.LocalGroups)
                foreach (var settingsEntry in localGroup)
                    settingsEntry.LocalValueReset(settings);
            foreach (var extensionGroup in vm.ExtensionGroups)
                foreach (var settingsEntry in extensionGroup)
                    settingsEntry.ValueReset();

            if (TopLevel.GetTopLevel(this)?.ViewContainer is TabViewContainer container)
                container.ReloadNavigation();
        }
        finally
        {
            if (ReferenceEquals(_activeResetOperation, operation))
            {
                _activeResetOperation = null;
                if (restoreFocus
                    && IsCurrentLifetime(lifetime)
                    && ResetDefaultSettingsCard is { IsEffectivelyVisible: true, IsEffectivelyEnabled: true, Focusable: true })
                    _ = ResetDefaultSettingsCard.Focus();
            }
        }
    }

    private async void ReleaseNotesHyperlink_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activeReleaseNotesOperation is not null
            || CaptureLifetime() is not { } lifetime
            || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        var operation = new object();
        _activeReleaseNotesOperation = operation;
        var dialogCts = CancellationTokenSource.CreateLinkedTokenSource(lifetime.Token);
        var dialog = new ContentDialog
        {
            Title = I18NManager.GetResource(SettingsMainViewResources.ReleaseNoteDialog.Title),
            Content = new ProgressBar
            {
                IsIndeterminate = true
            },
            PrimaryButtonText = I18NManager.GetResource(ContentDialogResources.OkButtonContent),
            DefaultButton = ContentDialogButton.Primary
        };

        try
        {
            _ = PopulateReleaseNotesAsync(dialog, lifetime, operation, dialogCts.Token);
            _ = await viewContainer.ShowContentDialogAsync(dialog, lifetime.Token);
        }
        finally
        {
            dialogCts.Cancel();
            dialogCts.Dispose();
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
            var control = await SettingsPage.GetReleaseNotesAsync(dialogToken);
            if (dialogToken.IsCancellationRequested
                || !IsCurrentLifetime(lifetime)
                || !ReferenceEquals(_activeReleaseNotesOperation, operation))
                return;

            RefreshUpdateStatus();
            dialog.Title = SettingsPage.ReleaseTitle;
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
                dialog.Title = SettingsPage.ReleaseTitle;
                dialog.Content = SettingsPage.CreateReleaseNotes(null);
            }
        }
    }

    private async void CheckForUpdateButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activeUpdateOperation is not null
            || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activeUpdateOperation = operation;
        CheckForUpdateButton.IsEnabled = false;
        UpdateStatusInfoBar.Mode = InfoBarMode.Info;
        UpdateStatusInfoBar.Text = I18NManager.GetResource(SettingsMainViewResources.CheckingForUpdate);
        var downloadCompleted = false;
        try
        {
            await AppInfo.AppVersion.CheckForUpdateAsync(lifetime.Token);
            if (!IsCurrentLifetime(lifetime) || !ReferenceEquals(_activeUpdateOperation, operation))
                return;

            RefreshUpdateStatus();

            if (AppInfo.AppVersion is not
                {
                    UpdateAvailable: true,
                    NewestAppReleaseModel: { } release
                }
                || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
                return;

            if (!AppInfo.AppVersion.UsesVelopack)
            {
                _ = await viewContainer.ShowContentDialogAsync(new()
                {
                    Title = SettingsPage.GetReleaseTitle(release.Version),
                    Content = SettingsPage.CreateReleaseNotes(release),
                    PrimaryButtonText = I18NManager.GetResource(ContentDialogResources.OkButtonContent),
                    DefaultButton = ContentDialogButton.Primary
                }, lifetime.Token);
                return;
            }

            UpdateStatusInfoBar.Mode = InfoBarMode.Info;
            UpdateStatusInfoBar.Text = I18NManager.GetResource(
                SettingsMainViewResources.UpdateDownloadProgressFormatted,
                0);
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

                        UpdateStatusInfoBar.Mode = InfoBarMode.Info;
                        UpdateStatusInfoBar.Text = I18NManager.GetResource(
                            SettingsMainViewResources.UpdateDownloadProgressFormatted,
                            value);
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

                UpdateStatusInfoBar.Mode = InfoBarMode.Error;
                UpdateStatusInfoBar.Text = I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadFailed);
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                    I18NManager.GetResource(SettingsMainViewResources.UpdateDownloadFailed),
                    exception.Message);
                return;
            }

            if (TopLevel.GetTopLevel(this)?.ViewContainer is not { } currentViewContainer)
                return;

            UpdateStatusInfoBar.Mode = InfoBarMode.Success;
            var readyVersion = AppInfo.AppVersion.PendingUpdateVersion ?? release.Version;
            var readyMessage = I18NManager.GetResource(
                SettingsMainViewResources.UpdateDownloadReadyFormatted,
                readyVersion);
            UpdateStatusInfoBar.Text = readyMessage;
            currentViewContainer.ShowSuccess(readyMessage);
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
                CheckForUpdateButton.IsEnabled = true;
            }
        }
    }

    private void RefreshUpdateStatus()
    {
        if (DataContext is SettingsPageViewModel vm)
            vm.RefreshLastCheckedUpdate();

        var updateState = AppInfo.AppVersion.UpdateState;
        var (mode, resource) = updateState switch
        {
            UpdateState.UpToDate => (InfoBarMode.Success, SettingsMainViewResources.IsUpToDate),
            UpdateState.MajorUpdate => (InfoBarMode.Warning, SettingsMainViewResources.UpdateAvailable.Major),
            UpdateState.MinorUpdate => (InfoBarMode.Warning, SettingsMainViewResources.UpdateAvailable.Minor),
            UpdateState.BuildUpdate => (InfoBarMode.Warning, SettingsMainViewResources.UpdateAvailable.Build),
            UpdateState.Insider => (InfoBarMode.Info, SettingsMainViewResources.IsInsider),
            UpdateState.Unknown => (InfoBarMode.Info, SettingsMainViewResources.UpdateAvailable.Unknown),
            _ => throw new ArgumentOutOfRangeException(nameof(updateState), updateState, null)
        };
        UpdateStatusInfoBar.Mode = mode;
        UpdateStatusInfoBar.Text = I18NManager.GetResource(resource);
    }

    private async void ExportSettingsPlainText_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activeExportOperation is not null
            || DataContext is not SettingsPageViewModel vm
            || CaptureLifetime() is not { } lifetime
            || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer, StorageProvider: { } provider })
            return;

        var operation = new object();
        _activeExportOperation = operation;
        try
        {
            if (!provider.CanSave)
            {
                viewContainer.ShowError(I18NManager.GetResource(MiscResources.ExceptionEncountered));
                return;
            }

            using var file = await provider.SaveFilePickerAsync(new()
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

                YamlSerializer.Serialize(stream, vm.AppSettings, SettingsSerializerContext.Default.AppSettings);
                await stream.FlushAsync(lifetime.Token);
            }

            if (IsCurrentLifetime(lifetime)
                && ReferenceEquals(_activeExportOperation, operation)
                && TopLevel.GetTopLevel(this)?.ViewContainer is { } currentViewContainer)
                currentViewContainer.ShowSuccess(I18NManager.GetResource(SettingsMainViewResources.ExportSettingsSuccess));
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (IsCurrentLifetime(lifetime)
                && ReferenceEquals(_activeExportOperation, operation)
                && TopLevel.GetTopLevel(this)?.ViewContainer is { } currentViewContainer)
                currentViewContainer.ShowError(exception.Message, exception.StackTrace);
        }
        finally
        {
            if (ReferenceEquals(_activeExportOperation, operation))
                _activeExportOperation = null;
        }
    }

    private async void ImportSettingsPlaintext_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activeImportOperation is not null
            || DataContext is not SettingsPageViewModel vm
            || CaptureLifetime() is not { } lifetime
            || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer, StorageProvider: { } provider })
            return;

        var operation = new object();
        _activeImportOperation = operation;
        try
        {
            if (!provider.CanOpen)
            {
                viewContainer.ShowError(I18NManager.GetResource(MiscResources.ExceptionEncountered));
                return;
            }

            var files = await provider.OpenFilePickerAsync(new()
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

                appSettings = LegacyAppSettingsMigration.Deserialize(stream);
            }

            if (!IsCurrentLifetime(lifetime)
                || !ReferenceEquals(_activeImportOperation, operation)
                || TopLevel.GetTopLevel(this)?.ViewContainer is not { } currentViewContainer)
                return;

            if (appSettings is null)
            {
                currentViewContainer.ShowError(I18NManager.GetResource(MiscResources.ExceptionEncountered), file.Name);
                return;
            }

            foreach (var localGroup in vm.LocalGroups)
                foreach (var settingsEntry in localGroup)
                    settingsEntry.LocalValueReset(appSettings);
            currentViewContainer.ShowSuccess(I18NManager.GetResource(SettingsMainViewResources.ImportSettingsSuccess), file.Name);
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (IsCurrentLifetime(lifetime)
                && ReferenceEquals(_activeImportOperation, operation)
                && TopLevel.GetTopLevel(this)?.ViewContainer is { } currentViewContainer)
                currentViewContainer.ShowError(exception.Message, exception.StackTrace);
        }
        finally
        {
            if (ReferenceEquals(_activeImportOperation, operation))
                _activeImportOperation = null;
        }
    }

    private async void DeleteFileCacheEntryButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_activePurgeCacheOperation is not null
            || CaptureLifetime() is not { } lifetime)
            return;

        var operation = new object();
        _activePurgeCacheOperation = operation;
        DeleteFileCacheCard.IsEnabled = false;
        try
        {
            var purge = PurgeCacheAsyncHook ?? App.AppViewModel.FileCache.TryPurgeAsync;
            var cleared = await purge(lifetime.Token);
            if (!IsCurrentLifetime(lifetime))
                return;

            if (cleared)
                ShowClearData(ClearDataKind.FileCache);
            else
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(I18NManager.GetResource(SettingsMainViewResources.DeleteFileCacheEntry.Incomplete));
        }
        catch (OperationCanceledException) when (lifetime.Token.IsCancellationRequested)
        {
        }
        catch (Exception exception)
        {
            if (IsCurrentLifetime(lifetime))
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(I18NManager.GetResource(SettingsMainViewResources.DeleteFileCacheEntry.Incomplete), exception.Message);
        }
        finally
        {
            if (ReferenceEquals(_activePurgeCacheOperation, operation))
            {
                _activePurgeCacheOperation = null;
                DeleteFileCacheCard.IsEnabled = true;
            }
        }
    }

    private void DeleteSearchHistoriesButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (!IsLoaded)
            return;

        App.AppViewModel.HistoryPersistHelper.SearchHistoryEntries.Clear();
        ShowClearData(ClearDataKind.SearchHistory);
    }

    private async void DeleteBrowseHistoriesButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (_isConfirmingBrowseHistoryClear || CaptureLifetime() is not { } lifetime
            || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        _isConfirmingBrowseHistoryClear = true;
        try
        {
            var result = await viewContainer.ShowContentDialogAsync(new()
            {
                Title = DeleteBrowseHistoriesCard.Header,
                Content = I18NManager.GetResource(SettingsMainViewResources.ResetSettingConfirmationDialogContent),
                PrimaryButtonText = I18NManager.GetResource(ContentDialogResources.OkButtonContent),
                CloseButtonText = I18NManager.GetResource(ContentDialogResources.CancelButtonContent),
                DefaultButton = ContentDialogButton.Close
            }, lifetime.Token);
            if (result is not ContentDialogResult.Primary || !IsCurrentLifetime(lifetime))
                return;

            App.AppViewModel.HistoryPersistHelper.ClearBrowseHistory();
            ShowClearData(ClearDataKind.BrowseHistory);
        }
        finally
        {
            if (IsCurrentLifetime(lifetime))
                _isConfirmingBrowseHistoryClear = false;
        }
    }

    private void DeleteDownloadHistoriesButton_OnClicked(object? sender, RoutedEventArgs e)
    {
        if (!IsLoaded)
            return;

        App.AppViewModel.HistoryPersistHelper.DownloadManager.ClearTasks();
        ShowClearData(ClearDataKind.DownloadHistory);
    }

    public void ShowClearData(ClearDataKind kind)
    {
        if (!IsLoaded || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer })
            return;
        viewContainer.ShowSuccess(I18NManager.GetResource(kind switch
        {
            ClearDataKind.FileCache => EnumResources.ClearDataKind.FileCache,
            ClearDataKind.BrowseHistory => EnumResources.ClearDataKind.BrowseHistory,
            ClearDataKind.SearchHistory => EnumResources.ClearDataKind.SearchHistory,
            ClearDataKind.DownloadHistory => EnumResources.ClearDataKind.DownloadHistory,
            _ => throw new ArgumentOutOfRangeException(nameof(kind), kind, null)
        }));
    }

    private async void AboutPageButton_OnClicked(object? sender, RoutedEventArgs e) =>
        await PushSubPageAsync(static () => new AboutPage());

    private async void HelpPageButton_OnClicked(object? sender, RoutedEventArgs e) =>
        await PushSubPageAsync(static () => new HelpPage());

    private async void NavigationSettingsButton_OnClicked(object? sender, RoutedEventArgs e) =>
        await PushSubPageAsync(static () => new NavigationSettingsPage());

    private sealed record ViewLifetime(CancellationTokenSource Source, CancellationToken Token);
}
