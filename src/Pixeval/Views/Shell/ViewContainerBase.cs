// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Pixeval.Controls;
using Pixeval.Localization;

namespace Pixeval.Views.Shell;

public abstract class ViewContainerBase : ContentControl
{
    private readonly Queue<INotification> _pendingNotifications = [];
    protected WindowNotificationManager? Manager;
    protected ContentDialogHost DialogHost = null!;

    public abstract void NavigateTo(Page page, bool removeCurrentPage = false);

    protected void RegisterContentDialogHost(TopLevel? topLevel)
    {
        if (topLevel is not null)
            DialogHost = new(topLevel);
    }

    public Task<ContentDialogResult> ShowContentDialogAsync(ContentDialog dialog, CancellationToken token = default) =>
        DialogHost.ShowAsync(dialog, token);

    public Task<ContentDialogResult> CreateOkCancelAsync(string title, object? content, CancellationToken token = default) =>
        ShowContentDialogAsync(new()
        {
            Title = title,
            Content = content,
            PrimaryButtonText = Strings.ContentDialogOkButtonContent(),
            CloseButtonText = Strings.ContentDialogCancelButtonContent(),
            DefaultButton = ContentDialogButton.Primary
        }, token);

    public Task<ContentDialogResult> CreateAcknowledgementAsync(string title, object? content, CancellationToken token = default) =>
        ShowContentDialogAsync(new()
        {
            Title = title,
            Content = content,
            PrimaryButtonText = Strings.ContentDialogOkButtonContent(),
            DefaultButton = ContentDialogButton.Primary
        }, token);

    public Task<ContentDialogResult> CreateAcknowledgementTaskAsync(string title, Func<ContentDialog, Task> updateAsync, CancellationToken token = default)
    {
        var contentDialog = new ContentDialog
        {
            Title = title,
            Content = new ProgressBar
            {
                IsIndeterminate = true
            },
            PrimaryButtonText = Strings.ContentDialogOkButtonContent(),
            DefaultButton = ContentDialogButton.Primary
        };
        _ = updateAsync(contentDialog);
        return ShowContentDialogAsync(contentDialog, token);
    }

    public void ShowNotification(INotification notification)
    {
        if (Manager is null)
        {
            _pendingNotifications.Enqueue(notification);
            return;
        }

        Manager.Show(notification);
    }

    protected void FlushPendingNotifications()
    {
        if (Manager is null)
            return;
        while (_pendingNotifications.TryDequeue(out var notification))
            Manager.Show(notification);
    }

    public void ShowNotification(NotificationType type, string title, string? content = null)
    {
        ShowNotification(new Notification(title, content, type));
    }

    public void ShowInformation(string title, string? content = null) => ShowNotification(NotificationType.Information, title, content);

    public void ShowSuccess(string title, string? content = null) => ShowNotification(NotificationType.Success, title, content);

    public void ShowWarning(string title, string? content = null) => ShowNotification(NotificationType.Warning, title, content);

    public void ShowError(string title, string? content = null) => ShowNotification(NotificationType.Error, title, content);
}
