// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Pixeval.Pixiv;

namespace Pixeval.Views.Works;

public static class BookmarkTagSelectorFlyoutHelper
{
    public static async Task ShowAsync(
        Control placementTarget,
        SimpleWorkKind workType,
        long workId,
        Func<(bool IsPrivate, IReadOnlyList<string>? Tags), Task> onTagsSelected,
        PlacementMode placement = PlacementMode.Bottom,
        CancellationToken cancellationToken = default)
    {
        if (cancellationToken.IsCancellationRequested)
            return;

        var provider = UiServices.GetProvider(placementTarget);
        if (placementTarget.FindAncestorOfType<ContextMenu>() is { } menu)
        {
            placementTarget = menu.PlacementTarget ?? menu.Parent as Control ?? placementTarget;
            menu.Close();
            await Dispatcher.UIThread.InvokeAsync(() => { }, DispatcherPriority.Background);
        }

        var loading = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        var loadingToken = loading.Token;
        CancellationTokenRegistration cancellation = default;
        var isClosed = false;
        var flyout = new Flyout
        {
            Placement = placement
        };
        var tagSelector = new TagSelector
        {
            WorkKind = workType,
            WorkId = workId
        };
        UiServices.SetProvider(tagSelector, provider);
        var content = new Border
        {
            Width = 340,
            CornerRadius = new CornerRadius(8),
            Padding = new Thickness(6),
            Child = tagSelector
        };
        flyout.Content = content;
        var topLevel = TopLevel.GetTopLevel(placementTarget);
        if (topLevel is not null)
        {
            content.MaxWidth = Math.Max(0, topLevel.ClientSize.Width - 48);
            topLevel.SizeChanged += OnSizeChanged;
        }
        var isSubmitting = false;
        tagSelector.TagsSelected += OnTagsSelected;
        flyout.Opened += (_, _) =>
        {
            // The invoking context-menu item has already detached. Give the new
            // popup its own keyboard route immediately, including while loading.
            if (tagSelector.FindAncestorOfType<FlyoutPresenter>() is { } presenter)
            {
                presenter.Focusable = true;
                presenter.Focus(NavigationMethod.Tab);
            }
        };
        flyout.Closed += (_, _) =>
        {
            isClosed = true;
            tagSelector.TagsSelected -= OnTagsSelected;
            if (topLevel is not null)
                topLevel.SizeChanged -= OnSizeChanged;
            cancellation.Dispose();
            loading.Cancel();
            loading.Dispose();
        };
        flyout.ShowAt(placementTarget);
        cancellation = cancellationToken.Register(() =>
        {
            if (Dispatcher.UIThread.CheckAccess())
                Hide();
            else
                Dispatcher.UIThread.Post(Hide);
        });
        // Registration can synchronously close the popup if cancellation raced ShowAt.
        if (isClosed)
            cancellation.Dispose();
        try
        {
            await tagSelector.ResetSourceAsync(loadingToken);
        }
        catch (OperationCanceledException) when (loadingToken.IsCancellationRequested)
        {
        }
        return;

        void Hide()
        {
            if (!isClosed)
                flyout.Hide();
        }

        void OnSizeChanged(object? sender, SizeChangedEventArgs e) => content.MaxWidth = Math.Max(0, e.NewSize.Width - 48);

        void OnTagsSelected(TagSelector sender, (bool IsPrivate, IReadOnlyList<string>? Tags) e)
        {
            if (isSubmitting || isClosed || cancellationToken.IsCancellationRequested)
                return;
            isSubmitting = true;
            var submittedFrom = TopLevel.GetTopLevel(tagSelector)?.FocusManager?.GetFocusedElement() as Control;
            // Disabling the focused confirm button otherwise drops the popup's
            // keyboard route, including Escape while the request is pending.
            if (tagSelector.FindAncestorOfType<FlyoutPresenter>() is { } presenter)
            {
                presenter.Focusable = true;
                presenter.Focus();
            }
            tagSelector.IsEnabled = false;
            placementTarget.RunInteraction(async () =>
            {
                try
                {
                    await onTagsSelected(e);
                    flyout.Hide();
                }
                finally
                {
                    isSubmitting = false;
                    tagSelector.IsEnabled = true;
                    if (flyout.IsOpen && submittedFrom is { IsEffectivelyEnabled: true, IsEffectivelyVisible: true })
                        submittedFrom.Focus();
                }
            });
        }
    }
}
