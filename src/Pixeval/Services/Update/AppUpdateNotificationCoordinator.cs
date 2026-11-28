// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading.Tasks;
using Pixeval.Config;
using Pixeval.Localization;
using Pixeval.Services.Core;
using Pixeval.Utilities;
using Pixeval.Views.Settings;

namespace Pixeval.Services.Update;

public class AppUpdateNotificationCoordinator : IAppUpdateNotificationCoordinator
{
    private readonly AppSettings _appSettings;
    private readonly IDialogService _dialogs;
    private readonly INotificationService _notifications;
    private readonly FileLogger? _logger;
    private bool _automaticUpdateStarted;
    private bool _checkingForUpdates;

    public AppUpdateNotificationCoordinator(
        AppSettings appSettings,
        IDialogService dialogs,
        INotificationService notifications,
        FileLogger? logger = null)
    {
        _appSettings = appSettings;
        _dialogs = dialogs;
        _notifications = notifications;
        _logger = logger;
    }

    public async Task CheckAndNotifyUpdatesAsync()
    {
        if (_checkingForUpdates)
            return;

        _checkingForUpdates = true;
        try
        {
            if (AppInfo.AppVersion.UsesVelopack)
            {
                StartAutomaticUpdate();
                if (_appSettings.ApplicationSettings.ShowReleaseNotesOnStartup && _appSettings.IsNewVersion
                    && await AppInfo.AppVersion.GetCurrentAppReleaseModelAsync() is { } currentRelease)
                {
                    await ShowReleaseAnnouncementAsync(SettingsPage.ReleaseTitle, currentRelease);
                }

                return;
            }

            var checkTask = AppInfo.AppVersion.CheckForUpdateAsync();
            var completedTask = await Task.WhenAny(checkTask, Task.Delay(TimeSpan.FromSeconds(6)));
            if (completedTask != checkTask)
            {
                _logger?.LogWarning("CheckForUpdateAsync timed out after 6 seconds.", null);
                return;
            }
            await checkTask;

            if (_appSettings.IsNewVersion)
            {
                await ShowReleaseAnnouncementAsync(SettingsPage.ReleaseTitle, AppInfo.AppVersion.CurrentAppReleaseModel);
            }

            if (AppInfo.AppVersion is { UpdateAvailable: true, NewestAppReleaseModel: { } release })
            {
                await ShowReleaseAnnouncementAsync(SettingsPage.GetReleaseTitle(release.Version), release);
            }
        }
        catch (Exception ex)
        {
            _logger?.LogError(nameof(CheckAndNotifyUpdatesAsync), ex);
        }
        finally
        {
            _checkingForUpdates = false;
        }
    }

    private async Task ShowReleaseAnnouncementAsync(string title, Pixeval.Update.AppRelease? release)
    {
        if (_appSettings.ApplicationSettings.ShowReleaseNotesOnStartup
            && await _dialogs.ShowReadingSheetAsync(title, SettingsPage.CreateReleaseNotes(release),
                secondaryAction: Strings.SettingsMainViewReleaseNoteDialogDontShowAgain()))
        {
            _appSettings.ApplicationSettings.ShowReleaseNotesOnStartup = false;
            AppInfo.SaveAppSettings(_appSettings);
        }
    }

    private void StartAutomaticUpdate()
    {
        if (_automaticUpdateStarted)
            return;

        _automaticUpdateStarted = true;
        _ = DownloadVelopackUpdateAutomaticallyAsync();
    }

    private async Task DownloadVelopackUpdateAutomaticallyAsync()
    {
        try
        {
            await AppInfo.AppVersion.CheckForUpdateAsync();
            if (AppInfo.AppVersion is not
                {
                    UpdateAvailable: true,
                    NewestVersion: { } version
                })
                return;

            if (!await AppInfo.AppVersion.DownloadUpdateAsync())
                return;

            var readyVersion = AppInfo.AppVersion.PendingUpdateVersion ?? version;
            _notifications.ShowSuccess(Strings.SettingsMainViewUpdateDownloadReadyFormatted(version: readyVersion));
        }
        catch (Exception exception)
        {
            _logger?.LogError(nameof(DownloadVelopackUpdateAutomaticallyAsync), exception);
        }
    }
}
