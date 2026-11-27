// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;

namespace Pixeval.Views.ViewContainers;

public abstract partial class ViewContainerBase : ContentControl
{
    private readonly Queue<INotification> _pendingNotifications = [];
    protected WindowNotificationManager? Manager;
    protected abstract Panel DialogPanel { get; }

    public abstract void NavigateTo(Page page, bool removeCurrentPage = false);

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
