// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Material3Expressive.Components;
using MaterialSymbols;

namespace Pixeval.Views.Shell;

public sealed record NotificationVisuals(string Message, string? ActionLabel, SnackbarDuration Duration,
    MaterialSymbolCodepoint Symbol) : ISnackbarVisuals
{
    public bool WithDismissAction => true;
}

public abstract partial class ViewContainerBase : ContentControl
{
    private readonly CancellationTokenSource _notificationLifetime = new();
    public SnackbarHostState Messages { get; } = new();
    protected abstract Panel DialogPanel { get; }

    public abstract void NavigateTo(Page page, bool removeCurrentPage = false);

    public void ShowInformation(string title, string? content = null) =>
        _ = ShowMessageAsync(title, content, SnackbarDuration.Short, MaterialSymbolCodepoint.Info);

    public void ShowSuccess(string title, string? content = null) =>
        _ = ShowMessageAsync(title, content, SnackbarDuration.Short, MaterialSymbolCodepoint.CheckCircle);

    public void ShowWarning(string title, string? content = null) =>
        _ = ShowMessageAsync(title, content, SnackbarDuration.Long, MaterialSymbolCodepoint.Warning);

    public void ShowError(string title, string? content = null) =>
        _ = ShowMessageAsync(title, content, SnackbarDuration.Long, MaterialSymbolCodepoint.Error);

    internal void ShowNotification(Avalonia.Controls.Notifications.NotificationType type, string title, string? content)
    {
        if (type == Avalonia.Controls.Notifications.NotificationType.Error)
            ShowError(title, content);
        else if (type == Avalonia.Controls.Notifications.NotificationType.Warning)
            ShowWarning(title, content);
        else if (type == Avalonia.Controls.Notifications.NotificationType.Success)
            ShowSuccess(title, content);
        else
            ShowInformation(title, content);
    }

    private async Task ShowMessageAsync(string title, string? content, SnackbarDuration duration, MaterialSymbolCodepoint symbol)
    {
        if (_notificationLifetime.IsCancellationRequested)
            return;

        var token = _notificationLifetime.Token;
        var hasDetails = symbol == MaterialSymbolCodepoint.Error && !string.IsNullOrWhiteSpace(content);
        var message = hasDetails || string.IsNullOrWhiteSpace(content) ? title : $"{title}\n{content}";
        var action = hasDetails ? Strings.DownloadItemCheckErrorMessageInDetailItemLabel() : null;
        try
        {
            if (await Messages.ShowSnackbarAsync(new NotificationVisuals(message, action, duration, symbol), token)
                is SnackbarResult.ActionPerformed && !token.IsCancellationRequested)
                await AcknowledgeAsync(title, content);
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
    }

    protected void CloseNotifications()
    {
        _notificationLifetime.Cancel();
        _notificationLifetime.Dispose();
    }
}
