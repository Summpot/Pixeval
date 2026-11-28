// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Components;
using Pixeval.I18N;

namespace Pixeval.Views.ViewContainers;

public abstract partial class ViewContainerBase
{
    private readonly SemaphoreSlim _dialogGate = new(1, 1);

    public Task<bool> ConfirmAsync(object? title, string message, CancellationToken token = default) =>
        ShowAlertAsync(title, message, true, token);

    public Task AcknowledgeAsync(string title, string? message) =>
        ShowAlertAsync(title, message, false, default);

    private Task<bool> ShowAlertAsync(object? title, string? message, bool canCancel, CancellationToken token)
    {
        var result = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var dialog = new AlertDialog
        {
            Title = title,
            Content = new ScrollViewer { Content = new TextBlock { Text = message, TextWrapping = TextWrapping.Wrap } },
            ConfirmButton = ActionButton(ContentDialogResources.OkButtonContent, true),
            DismissButton = canCancel ? ActionButton(ContentDialogResources.CancelButtonContent, false) : null
        };
        dialog.DismissRequested += (_, _) => result.TrySetResult(false);
        return PresentAsync(dialog, AlertDialog.IsOpenProperty, AlertDialog.IsPresentedProperty, result, token);

        Button ActionButton(string key, bool confirmed)
        {
            var button = new Button { Content = I18NManager.GetResource(key) };
            if (this.TryFindResource("MaterialTextButtonTheme", ActualThemeVariant, out var resource))
                button.Theme = (ControlTheme) resource!;
            button.Click += (_, _) => result.TrySetResult(confirmed);
            return button;
        }
    }

    public Task ShowReadingSheetAsync(string title, Control content, CancellationToken token = default, bool showCloseButton = true)
    {
        var result = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var body = new ReadingSheetContent(title, content);
        body.CloseButton.IsVisible = showCloseButton;
        var sheet = new ModalBottomSheet { Content = body };
        body.CloseButton.Click += (_, _) => result.TrySetResult(false);
        sheet.DismissRequested += (_, _) => result.TrySetResult(false);
        return PresentAsync(sheet, ModalBottomSheet.IsOpenProperty, ModalBottomSheet.IsPresentedProperty, result, token);
    }

    private async Task<bool> PresentAsync(Control declaration, StyledProperty<bool> isOpen,
        DirectPropertyBase<bool> isPresented, TaskCompletionSource<bool> result, CancellationToken token)
    {
        Dispatcher.UIThread.VerifyAccess();
        try
        {
            await _dialogGate.WaitAsync(token);
        }
        catch (System.OperationCanceledException) when (token.IsCancellationRequested)
        {
            return false;
        }
        try
        {
            return await PresentCoreAsync(declaration, isOpen, isPresented, result, token);
        }
        finally
        {
            _dialogGate.Release();
        }
    }

    private async Task<bool> PresentCoreAsync(Control declaration, StyledProperty<bool> isOpen,
        DirectPropertyBase<bool> isPresented, TaskCompletionSource<bool> result, CancellationToken token)
    {
        if (!DialogPanel.IsAttachedToVisualTree() || token.IsCancellationRequested)
            return false;

        var closed = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        declaration.DetachedFromVisualTree += (_, _) =>
        {
            _ = result.TrySetResult(false);
            _ = closed.TrySetResult();
        };
        declaration.PropertyChanged += (_, e) =>
        {
            if (e.Property == isPresented && !declaration.GetValue(isPresented))
            {
                _ = result.TrySetResult(false);
                _ = closed.TrySetResult();
            }
        };

        DialogPanel.Children.Add(declaration);
        try
        {
            using var registration = token.Register(() => result.TrySetResult(false));
            declaration.SetValue(isOpen, true);
            var confirmed = await result.Task;
            declaration.SetValue(isOpen, false);
            if (declaration.GetValue(isPresented))
                await closed.Task;
            return confirmed && !token.IsCancellationRequested;
        }
        finally
        {
            _ = DialogPanel.Children.Remove(declaration);
        }
    }
}
