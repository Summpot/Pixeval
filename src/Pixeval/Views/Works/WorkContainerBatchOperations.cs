// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.VisualTree;
using Pixeval.Booru;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Mako;
using Pixeval.Pixiv;
using Pixeval.SauceNao;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.Views.Shell;

namespace Pixeval.Views.Works;

public static class WorkContainerBatchOperations
{
    public static Task AddAllToBookmarkAsync(
        Control sourceControl,
        IOperableViewViewModel? viewModel,
        object? singleTarget = null) =>
        AddToBookmarkAsync(sourceControl, viewModel, singleTarget, (false, null));

    public static async Task RequestAddToBookmarkWithTagSelectorAsync(
        Control placementTarget,
        IOperableViewViewModel? viewModel,
        object? target)
    {
        if (target is null && viewModel is not { SelectedEntries.Count: > 0 })
            return;

        var container = ResolveContainer(placementTarget);
        var token = container is not null
            ? container.BookmarkChannel.AcquireToken(container.AccountSession, container.AccountState)
            : CancellationToken.None;
        var accountId = container?.BookmarkChannel.AccountId ?? 0;
        var accountEpoch = container?.BookmarkChannel.AccountEpoch ?? 0;
        var accountState = container?.AccountState;
        object[] targets = target is null && viewModel is not null
            ? [.. viewModel.SelectedEntries]
            : [];

        var id = target switch
        {
            Illustration illust => illust.Id,
            Mako.Novel novel => novel.Id,
            BooruPost booru => long.TryParse(booru.Id, out var idLong) ? idLong : 0,
            _ => 0
        };

        var type = target is Mako.Novel || viewModel is NovelViewViewModel or SimpleOperableViewViewModel<Mako.Novel>
            ? SimpleWorkKind.Novel
            : SimpleWorkKind.Illustration;

        await BookmarkTagSelectorFlyoutHelper.ShowAsync(
            placementTarget,
            type,
            id,
            async e =>
            {
                if (container is not null && !container.IsCurrent(token, accountId, accountEpoch, accountState))
                    return;
                await AddToBookmarkTargetsAsync(placementTarget, container, targets, target, e, token);
            },
            PlacementMode.Bottom,
            token);
    }

    public static Task AddToBookmarkAsync(
        Control sourceControl,
        IOperableViewViewModel? viewModel,
        object? target,
        (bool IsPrivate, IReadOnlyList<string>? Tags) options)
    {
        var container = ResolveContainer(sourceControl);
        var token = container is not null
            ? container.BookmarkChannel.AcquireToken(container.AccountSession, container.AccountState)
            : CancellationToken.None;
        object[] targets = target is null && viewModel is not null
            ? [.. viewModel.SelectedEntries]
            : [];
        return AddToBookmarkTargetsAsync(sourceControl, container, targets, target, options, token);
    }

    private static async Task AddToBookmarkTargetsAsync(
        Control sourceControl,
        WorkContainer? container,
        object[] targets,
        object? target,
        (bool IsPrivate, IReadOnlyList<string>? Tags) options,
        CancellationToken token)
    {
        if (target is IWorkEntry workTarget)
        {
            var singleToken = token;
            var accountId = container?.BookmarkChannel.AccountId ?? 0;
            var accountEpoch = container?.BookmarkChannel.AccountEpoch ?? 0;
            var accountState = container?.AccountState;
            await sourceControl.GetRequiredUiService<WorkCommands>().AddToBookmarkCommand
                .ExecuteAsync(new BookmarkRequest(workTarget, options.IsPrivate, options.Tags));
            if (container is null || container.IsCurrent(singleToken, accountId, accountEpoch, accountState))
                ShowSuccessNotification(sourceControl, Strings.MiscAddedToBookmark());
            return;
        }

        if (targets.Length is 0)
            return;

        if (container is not null)
        {
            await RunBatchAsync(
                container,
                container.BookmarkChannel,
                value => container.IsBookmarkBatchPending = value,
                container.AddAllToBookmarkButton,
                targets,
                token,
                20,
                Strings.WorkContainerSelectedTooManyItemsForBookmarkTitle(),
                Strings.WorkContainerSelectedTooManyItemsContent(),
                async (items, isCurrent) =>
                {
                    var commands = sourceControl.GetRequiredUiService<WorkCommands>();
                    var completed = 0;
                    foreach (var item in items)
                    {
                        if (!isCurrent())
                            return;
                        if (item is not IWorkEntry work || BlockedContentHelper.IsBlockedPlaceholder(item))
                            continue;
                        if (await commands.AddToBookmarkAsync(work, options.IsPrivate, options.Tags))
                            completed++;
                    }

                    if (completed > 0 && isCurrent())
                        ShowSuccessNotification(sourceControl, Strings.WorkContainerAddedAllToBookmarkContentFormatted(count: completed));
                });
            return;
        }

        if (targets.Length >= 20
            && await ShowOkCancelAsync(
                sourceControl,
                Strings.WorkContainerSelectedTooManyItemsForBookmarkTitle(),
                Strings.WorkContainerSelectedTooManyItemsContent(),
                token) is not ContentDialogResult.Primary)
            return;

        var fallbackCommands = sourceControl.GetRequiredUiService<WorkCommands>();
        var fallbackCompleted = 0;
        foreach (var item in targets)
        {
            if (item is IWorkEntry work && !BlockedContentHelper.IsBlockedPlaceholder(item)
                && await fallbackCommands.AddToBookmarkAsync(work, options.IsPrivate, options.Tags))
                fallbackCompleted++;
        }

        if (fallbackCompleted > 0)
            ShowSuccessNotification(sourceControl, Strings.WorkContainerAddedAllToBookmarkContentFormatted(count: fallbackCompleted));
    }

    public static async Task SaveAllAsync(Control sourceControl, IOperableViewViewModel? viewModel)
    {
        if (viewModel is not { SelectedEntries.Count: > 0 })
            return;

        object[] targets = [.. viewModel.SelectedEntries];
        if (ResolveContainer(sourceControl) is { } container)
        {
            var token = container.SaveChannel.AcquireToken(container.AccountSession, container.AccountState);
            await RunBatchAsync(
                container,
                container.SaveChannel,
                value => container.IsSaveBatchPending = value,
                container.SaveAllButton,
                targets,
                token,
                20,
                Strings.WorkContainerSelectedTooManyItemsForSaveTitle(),
                Strings.WorkContainerSelectedTooManyItemsContent(),
                (items, isCurrent) =>
                {
                    var saveCommand = sourceControl.GetRequiredUiService<WorkCommands>().SaveCommand;
                    var queuedCount = 0;
                    foreach (var target in items)
                    {
                        if (!isCurrent())
                            return Task.CompletedTask;
                        if (BlockedContentHelper.IsBlockedPlaceholder(target)
                            || !IsSavableEntry(target)
                            || !saveCommand.CanExecute(target))
                            continue;
                        saveCommand.Execute(target);
                        queuedCount++;
                    }

                    if (queuedCount > 0 && isCurrent())
                        ShowInformationNotification(sourceControl, Strings.WorkContainerDownloadItemsQueuedFormatted(count: queuedCount));
                    return Task.CompletedTask;
                });
            return;
        }

        if (targets.Length >= 20
            && await ShowOkCancelAsync(
                sourceControl,
                Strings.WorkContainerSelectedTooManyItemsForSaveTitle(),
                Strings.WorkContainerSelectedTooManyItemsContent(),
                CancellationToken.None) is not ContentDialogResult.Primary)
            return;

        var fallbackCommand = sourceControl.GetRequiredUiService<WorkCommands>().SaveCommand;
        var count = 0;
        foreach (var target in targets)
        {
            if (BlockedContentHelper.IsBlockedPlaceholder(target)
                || !IsSavableEntry(target)
                || !fallbackCommand.CanExecute(target))
                continue;
            fallbackCommand.Execute(target);
            count++;
        }

        if (count > 0)
            ShowInformationNotification(sourceControl, Strings.WorkContainerDownloadItemsQueuedFormatted(count: count));
    }

    public static async Task OpenAllInBrowserAsync(Control sourceControl, IOperableViewViewModel? viewModel)
    {
        if (viewModel is not { SelectedEntries.Count: > 0 })
            return;

        object[] targets = [.. viewModel.SelectedEntries];
        if (ResolveContainer(sourceControl) is { } container)
        {
            var token = container.OpenInBrowserChannel.AcquireToken(container.AccountSession, container.AccountState);
            await RunBatchAsync(
                container,
                container.OpenInBrowserChannel,
                value => container.IsOpenInBrowserBatchPending = value,
                container.OpenAllInBrowserButton,
                targets,
                token,
                16,
                Strings.WorkContainerSelectedTooManyItemsForOpenInBrowserTitle(),
                Strings.WorkContainerSelectedTooManyItemsForOpenInBrowserContent(),
                async (items, isCurrent) =>
                {
                    foreach (var selectedEntry in items)
                    {
                        if (!isCurrent() || TopLevel.GetTopLevel(container)?.Launcher is not { } launcher)
                            return;
                        if (GetWebsiteUri(selectedEntry) is { } uri)
                            _ = await launcher.LaunchUriAsync(uri);
                    }
                });
            return;
        }

        if (targets.Length > 15
            && await ShowOkCancelAsync(
                sourceControl,
                Strings.WorkContainerSelectedTooManyItemsForOpenInBrowserTitle(),
                Strings.WorkContainerSelectedTooManyItemsForOpenInBrowserContent(),
                CancellationToken.None) is not ContentDialogResult.Primary)
            return;

        foreach (var selectedEntry in targets)
        {
            if (GetWebsiteUri(selectedEntry) is { } uri)
                await sourceControl.LauncherService.LaunchUriAsync(uri);
        }
    }

    private static async Task RunBatchAsync(
        WorkContainer container,
        WorkContainer.BatchChannelState channel,
        Action<bool> setPending,
        CommandBarButton button,
        object[] targets,
        CancellationToken token,
        int confirmThresholdInclusive,
        string confirmTitle,
        string confirmContent,
        Func<object[], Func<bool>, Task> executeAsync)
    {
        if (!container.IsLoaded || channel.Batch is not null || targets.Length is 0 || token.IsCancellationRequested)
            return;

        var batch = new object();
        var accountId = channel.AccountId;
        var accountEpoch = channel.AccountEpoch;
        var accountState = container.AccountState;
        channel.Batch = batch;
        setPending(true);
        var restoreConfirmationFocus = false;
        try
        {
            if (targets.Length >= confirmThresholdInclusive
                && await ShowOkCancelAsync(container, confirmTitle, confirmContent, token) is not ContentDialogResult.Primary)
            {
                restoreConfirmationFocus = !token.IsCancellationRequested;
                return;
            }

            if (!container.IsCurrent(token, accountId, accountEpoch, accountState))
                return;

            await executeAsync(targets, () => container.IsCurrent(token, accountId, accountEpoch, accountState));
        }
        finally
        {
            if (ReferenceEquals(channel.Batch, batch))
            {
                channel.Batch = null;
                setPending(false);
                if (restoreConfirmationFocus && !token.IsCancellationRequested)
                    container.RestoreBatchFocus(button);
            }
        }
    }

    private static WorkContainer? ResolveContainer(Control control) =>
        control as WorkContainer ?? control.FindAncestorOfType<WorkContainer>();

    private static Task<ContentDialogResult> ShowOkCancelAsync(
        Control sourceControl,
        string title,
        string content,
        CancellationToken token) =>
        TopLevel.GetTopLevel(sourceControl)?.ViewContainer is { } viewContainer
            ? viewContainer.CreateOkCancelAsync(title, content, token)
            : sourceControl.Dialogs.CreateOkCancelAsync(title, content, token);

    private static void ShowInformationNotification(Control sourceControl, string title)
    {
        if (TopLevel.GetTopLevel(sourceControl)?.ViewContainer is { } viewContainer)
            viewContainer.ShowInformation(title);
        else
            sourceControl.Notifications.ShowInformation(title);
    }

    private static void ShowSuccessNotification(Control sourceControl, string title)
    {
        if (TopLevel.GetTopLevel(sourceControl)?.ViewContainer is { } viewContainer)
            viewContainer.ShowSuccess(title);
        else
            sourceControl.Notifications.ShowSuccess(title);
    }

    private static bool IsSavableEntry(object entry)
    {
        var unwrapped = entry is WorkEntry we ? we.AsWorkEntry : entry;
        return unwrapped is Illustration or Mako.Novel or BooruPost or SauceNaoItem;
    }

    private static Uri? GetWebsiteUri(object entry) => (entry is WorkEntry we ? we.AsWorkEntry : entry) switch
    {
        Illustration illust => illust.WebsiteUri,
        Mako.Novel novel => novel.WebsiteUri,
        BooruPost booru => booru.WebsiteUri,
        SauceNaoItem sauce => sauce.WebsiteUri,
        _ => null
    };
}
