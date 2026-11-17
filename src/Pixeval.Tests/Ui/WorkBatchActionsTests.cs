using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Threading;
using System.Threading.Channels;
using System.Threading.Tasks;
using System.Web;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Platform;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Input.Raw;
using Avalonia.Interactivity;
using Avalonia.Platform;
using Avalonia.Platform.Storage;
using Avalonia.Platform.Surfaces;
using Avalonia.Rendering.Composition;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using CommunityToolkit.Mvvm.Input;
using Mako.Global.Enum;
using Mako.Model;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Misaki;
using Pixeval.Controls;
using Pixeval.Download;
using Pixeval.I18N;
using Pixeval.Models.Database;
using Pixeval.Models.Database.Managers;
using Pixeval.Models.Download.Tasks;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.Views.Capability;
using Pixeval.Views.Work;
using static Pixeval.Tests.Ui.NovelReaderValidation;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class WorkBatchActionsTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task SaveBelowThresholdSnapshotsSelectionWithoutConfirmation(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 20);
        fixture.Select(Enumerable.Range(0, 19).ToArray());
        await fixture.ActivateAsync(fixture.Save);

        Assert.IsFalse(fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Any(),
            "Selecting 19 items (<20) must not show the large-batch Save confirmation dialog.");

        var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;
        await UntilAsync(() => manager.QueuedTasks.Count == 19);
        CollectionAssert.AreEquivalent(
            fixture.Entries.Take(19).Select(entry => entry.Id).ToArray(),
            manager.QueuedTasks.Select(GetTaskId).ToArray());
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.IsTrue(fixture.Save.IsEnabled);
        Assert.IsTrue(fixture.Host.Notifications.Any(n =>
            n.Type == NotificationType.Information
            && n.Title == I18NManager.GetResource(WorkContainerResources.DownloadItemsQueuedFormatted, 19)));
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task SaveLargeBatchConfirmationCancelRestoresFocusRejectsDuplicatesAndAcceptKeepsSnapshot(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 21);
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);

        var dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        Assert.AreEqual(I18NManager.GetResource(WorkContainerResources.SelectedTooManyItems.ForSaveTitle), dialog.Title);
        Assert.IsTrue(fixture.Work.IsSaveBatchPending);
        Assert.IsFalse(fixture.Save.IsEnabled, "Pending Save confirmation must disable SaveAllButton to block duplicate input.");
        Assert.IsFalse(fixture.Save.Focus(NavigationMethod.Tab), "Disabled SaveAllButton cannot accept duplicate keyboard focus.");

        fixture.Save.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        await fixture.RenderAsync();
        Assert.AreEqual(1, fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Count(),
            "Duplicate activation cannot open an overlapping Save confirmation dialog.");

        var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;
        fixture.PressKey(Key.Escape, PhysicalKey.Escape);
        await fixture.RenderAsync();
        Assert.IsFalse(fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Any());
        Assert.AreEqual(0, manager.QueuedTasks.Count, "Cancelling Save confirmation must not queue any download.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.IsTrue(fixture.Save.IsEnabled);
        fixture.AssertRestoredFocus(fixture.Save);

        await fixture.ActivateAsync(fixture.Save);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Select(20);
        await fixture.ActivateButtonAsync(dialog.GetVisualDescendants().OfType<Button>().Single(b => b.Name == "PART_PrimaryButton"));

        await UntilAsync(() => manager.QueuedTasks.Count == 20);
        CollectionAssert.AreEquivalent(
            fixture.Entries.Take(20).Select(entry => entry.Id).ToArray(),
            manager.QueuedTasks.Select(GetTaskId).ToArray(),
            "Mutating selection while the confirmation dialog is open cannot replace or append to the snapshot.");

        // Clearing selection during confirmation makes SaveAllButton disabled; cancelling must close overflow (if open) and restore focus to SelectionToggleButton.
        manager.ClearTasks();
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        _ = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Select();
        await fixture.RenderAsync();
        fixture.PressKey(Key.Escape, PhysicalKey.Escape);
        await fixture.RenderAsync();
        Assert.IsFalse(fixture.SelectionToolBar.IsOpen, "Fallback focus restoration must close SelectionToolBar overflow.");
        Assert.AreSame(fixture.SelectionToggle, fixture.Window.FocusManager?.GetFocusedElement(),
            "Disabled SaveAllButton must fall back to SelectionToggleButton.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.IsTrue(fixture.Host.Notifications.Any(n =>
            n.Type == NotificationType.Information
            && n.Title == I18NManager.GetResource(WorkContainerResources.DownloadItemsQueuedFormatted, 20)));
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task SaveSkipsBlockedAndNonSavableEntriesAndOmitsZeroQueuedToast(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 3, autoCompleteNovelContent: false);
        var blockedUsers = App.AppViewModel.AppServiceProvider.GetRequiredService<BlockedUserPersistentManager>();
        var blockedSource = Fixture.Sample(novel, 99, userId: 900099);
        blockedUsers.AddOrUpdate(BlockedContentModelHelper.CreateBlockedUserEntry(blockedSource switch
        {
            WorkBase work => work.User,
            _ => throw new InvalidOperationException()
        }));
        try
        {
            IArtworkInfo[] entries =
            [
                blockedSource,
                Fixture.Sample(novel, 10, userId: 900007),
                Fixture.Sample(novel, 11, userId: 900008)
            ];
            fixture.Work.SetSource(entries, fixture.Type);
            await fixture.RenderAsync();
            fixture.SyncModelFromView();
            fixture.Model.IsSelecting = true;
            await fixture.RenderAsync();

            var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;

            // Blocked placeholder only: skipped, 0 queued, no queued-count toast.
            fixture.Select(0);
            await fixture.ActivateAsync(fixture.Save);
            await fixture.RenderAsync();
            Assert.AreEqual(0, manager.QueuedTasks.Count, "Blocked placeholders must not enqueue download tasks.");
            Assert.IsFalse(fixture.Host.Notifications.Any(), "Zero queued items must not display a download toast.");

            // Non-savable entry (CanExecute == false): Execute(null) not invoked, 0 queued, no toast.
            var nonSavable = new NonSavableWorkViewModel(Fixture.Sample(novel, 12, userId: 900009));
            fixture.Model.SelectedEntries.Clear();
            fixture.Model.SelectedEntries.Add(nonSavable);
            await fixture.RenderAsync();
            await fixture.ActivateAsync(fixture.Save);
            await fixture.RenderAsync();
            Assert.AreEqual(0, nonSavable.SaveExecutions, "SaveCommand.Execute(null) must not run when CanExecute(null) is false.");
            Assert.AreEqual(0, manager.QueuedTasks.Count);
            Assert.IsFalse(fixture.Host.Notifications.Any());

            if (novel)
            {
                // Real in-flight Novel SaveCommand exposes CanExecute(null) == false until content completes.
                fixture.Items[1].SaveCommand.Execute(null);
                await UntilAsync(() => fixture.PendingNovelContentCount == 1);
                Assert.IsFalse(fixture.Items[1].SaveCommand.CanExecute(null));
                fixture.Model.SelectedEntries.Clear();
                fixture.Model.SelectedEntries.Add(fixture.Items[0]);
                fixture.Model.SelectedEntries.Add(nonSavable);
                fixture.Model.SelectedEntries.Add(fixture.Items[1]);
                fixture.Model.SelectedEntries.Add(fixture.Items[2]);
                await fixture.RenderAsync();
                await fixture.ActivateAsync(fixture.Save);

                await UntilAsync(() => fixture.PendingNovelContentCount == 2);
                fixture.CompletePendingNovelContent();
                await UntilAsync(() => manager.QueuedTasks.Count == 2);
                Assert.AreEqual(0, nonSavable.SaveExecutions);
                Assert.IsTrue(fixture.Host.Notifications.Any(n =>
                    n.Type == NotificationType.Information
                    && n.Title == I18NManager.GetResource(WorkContainerResources.DownloadItemsQueuedFormatted, 1)),
                    "Only the 1 newly savable entry queued by SaveAllButton should be counted.");
            }
            else
            {
                // Mixed blocked + non-savable + 2 valid illustrations: only the 2 valid entries execute & report count 2.
                fixture.Model.SelectedEntries.Clear();
                fixture.Model.SelectedEntries.Add(fixture.Items[0]);
                fixture.Model.SelectedEntries.Add(nonSavable);
                fixture.Model.SelectedEntries.Add(fixture.Items[1]);
                fixture.Model.SelectedEntries.Add(fixture.Items[2]);
                await fixture.RenderAsync();
                await fixture.ActivateAsync(fixture.Save);

                await UntilAsync(() => manager.QueuedTasks.Count == 2);
                Assert.AreEqual(0, nonSavable.SaveExecutions);
                CollectionAssert.AreEquivalent(
                    new[] { entries[1].Id, entries[2].Id },
                    manager.QueuedTasks.Select(GetTaskId).ToArray());
                Assert.IsTrue(fixture.Host.Notifications.Any(n =>
                    n.Type == NotificationType.Information
                    && n.Title == I18NManager.GetResource(WorkContainerResources.DownloadItemsQueuedFormatted, 2)));
            }
        }
        finally
        {
            _ = blockedUsers.TryDeleteByUserId(900099);
        }
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task SaveConfirmationCancelsOnLeaveSourceReplaceTabCloseAndAccountSwitch(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 21);
        var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;

        // 1) Navigating away unloads the container and dismisses the pending Save dialog.
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        var dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Host.Shell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Destination page" } });
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog), "Leaving the page must cancel and dismiss the Save confirmation dialog.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.AreEqual(0, manager.QueuedTasks.Count);

        fixture.Host.CloseDestinationAndReturn();
        await fixture.RenderAsync();
        Assert.IsTrue(fixture.Work.IsLoaded);

        // 2) Replacing source (SetSource) dismisses the dialog.
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Work.SetSource(fixture.Entries, fixture.Type);
        await fixture.RenderAsync();
        fixture.SyncModelFromView();
        fixture.Model.IsSelecting = true;
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog), "Replacing the source must dismiss the pending Save confirmation dialog.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.AreEqual(0, manager.QueuedTasks.Count);

        // 3) ResetEngine (reusing existing view model) also cancels and dismisses the dialog.
        await fixture.UseEngineAsync();
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Work.ResetEngine(novel
            ? fixture.Entries.Skip(1).Cast<Novel>().ToAsyncEnumerable()
            : fixture.Entries.Skip(1).Cast<Illustration>().ToAsyncEnumerable());
        await fixture.RenderAsync();
        await UntilAsync(() => fixture.Model.View.Count == 20);
        fixture.Items = fixture.Model.View.ToArray();
        Assert.IsNull(TopLevel.GetTopLevel(dialog), "ResetEngine must cancel the pending Save confirmation dialog.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.AreEqual(0, manager.QueuedTasks.Count);

        // 4) Account switch in another window dismisses the dialog cleanly (and preserves subsequent Save on new account).
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        var otherShell = App.CreateViewContainer();
        otherShell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Account switcher" } });
        var other = new Window { Width = 500, Height = 400, Content = otherShell };
        try
        {
            other.Show();
            await RenderAsync(other);
            await fixture.LoginAsync(900702);
            await fixture.RenderAsync();
            Assert.IsNull(TopLevel.GetTopLevel(dialog), "Account switch must dismiss any pending Save confirmation dialog.");
            Assert.IsFalse(fixture.Work.IsSaveBatchPending);
            Assert.AreEqual(0, manager.QueuedTasks.Count);

            // Clean follow-up Save still works under the new account.
            fixture.Select(0);
            await fixture.ActivateAsync(fixture.Save);
            await UntilAsync(() => manager.QueuedTasks.Count == 1);
        }
        finally
        {
            other.Close();
        }

        // 5) Closing the tab dismisses a newly opened Save confirmation dialog cleanly.
        fixture.Select(Enumerable.Range(0, 20).ToArray());
        await fixture.ActivateAsync(fixture.Save);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Host.Shell.ClosePage(fixture.Origin);
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog), "Closing the tab must dismiss the pending Save confirmation dialog.");
        Assert.IsFalse(fixture.Work.IsSaveBatchPending);
        Assert.AreEqual(1, manager.QueuedTasks.Count);
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task OpenInBrowserThresholdSnapshotDuplicateGuardAndCancelFocusRestore(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var launcher = new TestLauncher { ManualMode = true };
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 17, launcher: launcher);

        // 1) Boundary <= 15 (15 items): no confirmation dialog, duplicate input disabled while launching, snapshot preserved.
        fixture.Select(Enumerable.Range(0, 15).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);

        Assert.IsFalse(fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Any(),
            "Selecting 15 items (<=15) must not open a confirmation dialog.");
        var firstLaunch = await launcher.NextAsync();
        Assert.AreEqual(fixture.Entries[0].WebsiteUri, firstLaunch.Uri);
        Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.IsFalse(fixture.OpenInBrowser.IsEnabled, "OpenAllInBrowserButton must stay disabled while launches are pending.");

        fixture.PressKey(Key.Enter, PhysicalKey.Enter);
        fixture.OpenInBrowser.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        await fixture.RenderAsync();
        Assert.AreEqual(1, launcher.LaunchedUris.Count, "Duplicate activation cannot start overlapping browser launches.");

        // Mutate selection during active LaunchUriAsync loop.
        fixture.Select(16);
        launcher.AutoComplete = true;
        firstLaunch.Completion.SetResult(true);
        await UntilAsync(() => !fixture.Work.IsOpenInBrowserBatchPending);

        CollectionAssert.AreEqual(
            fixture.Entries.Take(15).Select(entry => entry.WebsiteUri).ToArray(),
            launcher.LaunchedUris.ToArray(),
            "OpenInBrowser must launch only the original 15 snapshotted URIs.");
        Assert.IsTrue(fixture.OpenInBrowser.IsEnabled);

        // 2) Boundary > 15 (16 items): confirmation dialog shown, cancel restores focus, accept preserves snapshot.
        launcher.Reset();
        launcher.AutoComplete = true;
        fixture.Select(Enumerable.Range(0, 16).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);

        var dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        Assert.AreEqual(I18NManager.GetResource(WorkContainerResources.SelectedTooManyItems.ForOpenInBrowser.Title), dialog.Title);
        Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.IsFalse(fixture.OpenInBrowser.IsEnabled);
        Assert.IsFalse(fixture.OpenInBrowser.Focus(NavigationMethod.Tab));

        fixture.OpenInBrowser.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        await fixture.RenderAsync();
        Assert.AreEqual(1, fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Count());

        fixture.PressKey(Key.Escape, PhysicalKey.Escape);
        await fixture.RenderAsync();
        Assert.IsFalse(fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Any());
        Assert.AreEqual(0, launcher.LaunchedUris.Count, "Cancelling OpenInBrowser confirmation must launch zero URIs.");
        Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.IsTrue(fixture.OpenInBrowser.IsEnabled);
        fixture.AssertRestoredFocus(fixture.OpenInBrowser);

        await fixture.ActivateAsync(fixture.OpenInBrowser);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Select(16);
        await fixture.ActivateButtonAsync(dialog.GetVisualDescendants().OfType<Button>().Single(b => b.Name == "PART_PrimaryButton"));

        await UntilAsync(() => !fixture.Work.IsOpenInBrowserBatchPending && launcher.LaunchedUris.Count == 16);
        CollectionAssert.AreEqual(
            fixture.Entries.Take(16).Select(entry => entry.WebsiteUri).ToArray(),
            launcher.LaunchedUris.ToArray(),
            "Confirming OpenInBrowser after mutating selection must launch only the original 16 snapshotted URIs.");
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task OpenInBrowserStopsRemainingLaunchesAcrossLifecycleEventsAndPreservesIndependentChannels(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var launcher = new TestLauncher { ManualMode = true };
        await using (var fixture = await Fixture.CreateAsync(novel, directory, count: 21, launcher: launcher, expiresIn: 2))
        {
            // 1) Leave / navigate away stops remaining launches without blocking another independent channel.
            fixture.Select(0, 1, 2);
            await fixture.ActivateAsync(fixture.OpenInBrowser);
            var launch = await launcher.NextAsync();
            fixture.Host.Shell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Second tab" } });
            await fixture.RenderAsync();
            Assert.IsFalse(fixture.Work.IsLoaded);
            Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
            launch.Completion.SetResult(true);
            await fixture.RenderAsync();
            Assert.AreEqual(1, launcher.LaunchedUris.Count, "Navigating away must prevent remaining URIs from launching.");
            fixture.Host.CloseDestinationAndReturn();
            await fixture.RenderAsync();

            // 2) Source replacement (SetSource) stops remaining launches.
            launcher.Reset();
            fixture.Select(0, 1, 2);
            await fixture.ActivateAsync(fixture.OpenInBrowser);
            launch = await launcher.NextAsync();
            fixture.Work.SetSource(fixture.Entries, fixture.Type);
            await fixture.RenderAsync();
            fixture.SyncModelFromView();
            fixture.Model.IsSelecting = true;
            await fixture.RenderAsync();
            Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
            launch.Completion.SetResult(true);
            await fixture.RenderAsync();
            Assert.AreEqual(1, launcher.LaunchedUris.Count, "Replacing source must stop remaining browser launches.");

            // 3) ResetEngine stops remaining launches.
            await fixture.UseEngineAsync();
            launcher.Reset();
            fixture.Select(0, 1, 2);
            await fixture.ActivateAsync(fixture.OpenInBrowser);
            launch = await launcher.NextAsync();
            fixture.Work.ResetEngine(novel
                ? fixture.Entries.Cast<Novel>().ToAsyncEnumerable()
                : fixture.Entries.Cast<Illustration>().ToAsyncEnumerable());
            await fixture.RenderAsync();
            await UntilAsync(() => fixture.Model.View.Count >= 20);
            fixture.Items = fixture.Model.View.ToArray();
            Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
            launch.Completion.SetResult(true);
            await fixture.RenderAsync();
            Assert.AreEqual(1, launcher.LaunchedUris.Count, "ResetEngine must stop remaining browser launches.");

            // 4) Account switch (A -> B and A -> B -> A) stops remaining launches, while same-account OAuth renewal preserves them.
            var otherShell = App.CreateViewContainer();
            otherShell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Account switcher" } });
            var other = new Window { Width = 500, Height = 400, Content = otherShell };
            try
            {
                other.Show();
                await RenderAsync(other);

                // 4a) Same-account OAuth renewal (900701 -> 900701) preserves pending OpenInBrowser batch!
                launcher.Reset();
                fixture.Select(0, 1);
                await fixture.ActivateAsync(fixture.OpenInBrowser);
                launch = await launcher.NextAsync();
                await Task.Delay(TimeSpan.FromSeconds(2.1));
                await App.AppViewModel.MakoClient.ValidateTokenAsync();
                await fixture.RenderAsync();
                Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending, "Same-account OAuth renewal must not cancel the active OpenInBrowser batch.");
                launcher.AutoComplete = true;
                launch.Completion.SetResult(true);
                await UntilAsync(() => !fixture.Work.IsOpenInBrowserBatchPending);
                Assert.AreEqual(2, launcher.LaunchedUris.Count);

                // 4b) Fast switch A -> B -> A stops remaining launches (only 1 launched).
                launcher.Reset();
                fixture.Select(0, 1, 2);
                await fixture.ActivateAsync(fixture.OpenInBrowser);
                launch = await launcher.NextAsync();
                await fixture.LoginAsync(900702);
                await fixture.LoginAsync(900701);
                await fixture.RenderAsync();
                Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
                launch.Completion.SetResult(true);
                await fixture.RenderAsync();
                Assert.AreEqual(1, launcher.LaunchedUris.Count, "Account switch A->B->A must prevent remaining URIs from launching.");

                // 4c) Channel independence: cancelling a Save confirmation dialog leaves an active OpenInBrowser batch intact, and vice versa.
                launcher.Reset();
                fixture.Select(Enumerable.Range(0, 20).ToArray());
                await fixture.ActivateAsync(fixture.OpenInBrowser);
                var openDialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
                await fixture.ActivateButtonAsync(openDialog.GetVisualDescendants().OfType<Button>().Single(b => b.Name == "PART_PrimaryButton"));
                launch = await launcher.NextAsync();
                Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending);

                await fixture.ActivateAsync(fixture.Save);
                _ = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
                Assert.IsTrue(fixture.Work.IsSaveBatchPending);
                Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending);
                fixture.PressKey(Key.Escape, PhysicalKey.Escape);
                await fixture.RenderAsync();
                Assert.IsFalse(fixture.Work.IsSaveBatchPending);
                Assert.IsTrue(fixture.Work.IsOpenInBrowserBatchPending, "Cancelling Save confirmation must not cancel an active OpenInBrowser batch.");
                launcher.AutoComplete = true;
                launch.Completion.SetResult(true);
                await UntilAsync(() => !fixture.Work.IsOpenInBrowserBatchPending && launcher.LaunchedUris.Count == 20);
            }
            finally
            {
                other.Close();
            }
        }

        // 5) Closing embedded container's tab stops remaining launches immediately.
        await using (var embedded = await Fixture.CreateAsync(novel, directory, count: 4, embedded: true, launcher: launcher))
        {
            launcher.Reset();
            embedded.Select(0, 1, 2);
            await embedded.ActivateAsync(embedded.OpenInBrowser);
            var launch = await launcher.NextAsync();
            embedded.Host.Shell.ClosePage(embedded.Origin);
            await embedded.RenderAsync();
            Assert.IsFalse(embedded.Work.IsLoaded);
            Assert.IsFalse(embedded.Work.IsOpenInBrowserBatchPending);
            launch.Completion.SetResult(true);
            await embedded.RenderAsync();
            Assert.AreEqual(1, launcher.LaunchedUris.Count, "Closing the tab must stop remaining browser launches.");
        }

        // 6) Null TopLevel / closing window before remaining launches also terminates safely without throwing.
        await using (var closedFixture = await Fixture.CreateAsync(novel, directory, count: 3, launcher: launcher))
        {
            launcher.Reset();
            closedFixture.Select(0, 1, 2);
            await closedFixture.ActivateAsync(closedFixture.OpenInBrowser);
            var launch = await launcher.NextAsync();
            closedFixture.Window.Close();
            await Dispatcher.UIThread.InvokeAsync(() => { });
            Assert.IsNull(TopLevel.GetTopLevel(closedFixture.Work));
            launch.Completion.SetResult(true);
            await Dispatcher.UIThread.InvokeAsync(() => { });
            Assert.AreEqual(1, launcher.LaunchedUris.Count);
            Assert.IsFalse(closedFixture.Work.IsOpenInBrowserBatchPending);
        }
    });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task OpenInBrowserConfirmationCancelsOnLeaveSourceReplaceTabCloseAndAccountSwitch(bool novel) => UiTestSession.RunAsync(TestContext, async directory =>
    {
        var launcher = new TestLauncher { ManualMode = false };
        await using var fixture = await Fixture.CreateAsync(novel, directory, count: 18, launcher: launcher);

        fixture.Select(Enumerable.Range(0, 16).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);
        var dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Host.Shell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Other page" } });
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog));
        Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.AreEqual(0, launcher.LaunchedUris.Count);
        fixture.Host.CloseDestinationAndReturn();
        await fixture.RenderAsync();

        fixture.Select(Enumerable.Range(0, 16).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Work.SetSource(fixture.Entries, fixture.Type);
        await fixture.RenderAsync();
        fixture.SyncModelFromView();
        fixture.Model.IsSelecting = true;
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog));
        Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.AreEqual(0, launcher.LaunchedUris.Count);

        fixture.Select(Enumerable.Range(0, 16).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        var otherShell = App.CreateViewContainer();
        otherShell.NavigateTo(new ContentPage { Content = new TextBlock { Text = "Account switcher" } });
        var other = new Window { Width = 500, Height = 400, Content = otherShell };
        try
        {
            other.Show();
            await RenderAsync(other);
            await fixture.LoginAsync(900702);
            await fixture.RenderAsync();
            Assert.IsNull(TopLevel.GetTopLevel(dialog));
            Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
            Assert.AreEqual(0, launcher.LaunchedUris.Count);
        }
        finally
        {
            other.Close();
        }

        fixture.Select(Enumerable.Range(0, 16).ToArray());
        await fixture.ActivateAsync(fixture.OpenInBrowser);
        dialog = fixture.Window.GetVisualDescendants().OfType<ContentDialog>().Single();
        fixture.Host.Shell.ClosePage(fixture.Origin);
        await fixture.RenderAsync();
        Assert.IsNull(TopLevel.GetTopLevel(dialog));
        Assert.IsFalse(fixture.Work.IsOpenInBrowserBatchPending);
        Assert.AreEqual(0, launcher.LaunchedUris.Count);
    });

    private static string GetTaskId(IDownloadTaskGroupBase task) => task switch
    {
        SingleImageDownloadTaskGroupBase single => single.Id,
        DownloadTaskGroup group => group.Id,
        _ => throw new InvalidOperationException($"Unexpected download task type: {task.GetType().FullName}")
    };

    private sealed record LaunchRequest(Uri Uri, TaskCompletionSource<bool> Completion);

    private sealed class TestLauncher : ILauncher
    {
        private Channel<LaunchRequest> _requests = Channel.CreateUnbounded<LaunchRequest>();

        internal bool ManualMode { get; set; }
        internal bool AutoComplete { get; set; }
        internal ConcurrentQueue<Uri> LaunchedUris { get; } = new();

        internal void Reset()
        {
            AutoComplete = !ManualMode;
            LaunchedUris.Clear();
            while (_requests.Reader.TryRead(out var stale))
                _ = stale.Completion.TrySetResult(false);
        }

        internal Task<LaunchRequest> NextAsync() => _requests.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(10));

        public async Task<bool> LaunchUriAsync(Uri uri)
        {
            LaunchedUris.Enqueue(uri);
            if (!ManualMode || AutoComplete)
                return true;

            var completion = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
            await _requests.Writer.WriteAsync(new(uri, completion));
            return await completion.Task;
        }

        public Task<bool> LaunchFileAsync(IStorageItem storageItem) => Task.FromResult(true);
    }

    private sealed class NonSavableWorkViewModel(IArtworkInfo entry) : IWorkViewModel
    {
        public int SaveExecutions { get; private set; }
        public bool IsBookmarkSupported => false;
        public IArtworkInfo Entry => entry;
        public bool LastBookmarkSucceeded => false;

        public IAsyncRelayCommand<(IReadOnlyList<string>? Tags, bool IsPrivate, Control? Control)> AddToBookmarkCommand { get; } =
            new AsyncRelayCommand<(IReadOnlyList<string>? Tags, bool IsPrivate, Control? Control)>(_ => Task.CompletedTask, _ => false);

        public IAsyncRelayCommand<Control?> BookmarkCommand { get; } =
            new AsyncRelayCommand<Control?>(_ => Task.CompletedTask, _ => false);

        public IAsyncRelayCommand<Control?> SaveCommand => _saveCommand ??= new AsyncRelayCommand<Control?>(_ =>
        {
            SaveExecutions++;
            return Task.CompletedTask;
        }, _ => false);

        private IAsyncRelayCommand<Control?>? _saveCommand;

        public event PropertyChangedEventHandler? PropertyChanged
        {
            add { }
            remove { }
        }
    }

    private sealed class Fixture : IAsyncDisposable
    {
        private const string ImageUri = "https://i.pximg.net/m3e/batch-actions.png";
        private readonly string _directory;
        private readonly ConcurrentBag<(long Id, TaskCompletionSource<string> Response)> _pendingNovelContent = [];
        private readonly LauncherWindowImpl? _launcherWindowImpl;
        private long _userId = 900701;

        internal OfflineSearchFixture Http { get; }
        internal SimpleWorkType Type { get; }
        internal IArtworkInfo[] Entries { get; }
        internal WorkContainer Work { get; }
        internal WorkView View { get; }
        internal IOperableViewViewModel Model { get; private set; }
        internal IWorkViewModel[] Items { get; set; }
        internal PageTestHost Host { get; }
        internal Page Origin { get; }
        internal Window Window { get; }
        internal CommandBar SelectionToolBar { get; }
        internal CommandBarToggleButton SelectionToggle { get; }
        internal CommandBarButton Save { get; }
        internal CommandBarButton OpenInBrowser { get; }
        internal int ExpiresIn { get; set; }

        private Fixture(bool novel, string directory, int count, bool embedded, ILauncher? launcher, int expiresIn, bool autoCompleteNovelContent)
        {
            _directory = directory;
            ExpiresIn = expiresIn;
            Type = novel ? SimpleWorkType.Novel : SimpleWorkType.Illustration;
            Http = new(App.AppViewModel.MakoClient);
            Http.AuthResponseFactory = (_, _) => Task.FromResult($$"""
                {"access_token":"fixture-actions-access-{{_userId}}","refresh_token":"fixture-actions-refresh-{{_userId}}",
                 "expires_in":{{ExpiresIn}},"token_type":"bearer","scope":"",
                 "user":{"id":{{_userId}},"name":"Fixture","account":"fixture","mail_address":"",
                  "is_premium":false,"x_restrict":0,"is_mail_authorized":true,"require_policy_agreement":false,
                  "profile_image_urls":{"px_16x16":"","px_50x50":"","px_170x170":""}
                 }
                }
                """);

            using (var image = AssetLoader.Open(new Uri("avares://Pixeval/Assets/Platforms/pixiv.png")))
            using (var bytes = new MemoryStream())
            {
                image.CopyTo(bytes);
                var imageBytes = bytes.ToArray();
                Http.ImageResponses[ImageUri] = imageBytes;
                Http.ImageResponses[NovelReaderFixture.ImageUri] = imageBytes;
            }

            Http.WorkCardResponseFactory = async (message, _) =>
            {
                if (message.RequestUri!.AbsolutePath != "/webview/v2/novel")
                    return "{}";

                var id = long.Parse(HttpUtility.ParseQueryString(message.RequestUri.Query)["id"]!);
                if (autoCompleteNovelContent)
                    return NovelReaderFixture.Html(id, "Fixture batch novel text " + id);

                var tcs = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
                _pendingNovelContent.Add((id, tcs));
                return await tcs.Task;
            };

            Entries = Enumerable.Range(0, count).Select(index => Sample(novel, index)).ToArray();
            var page = embedded ? null : new WorkRelatedPage(0, Type);
            Work = page?.FindControl<WorkContainer>("WorkContainer") ?? new WorkContainer();
            View = Work.FindControl<WorkView>("WorkView")!;
            View.LayoutType = ThumbnailLayoutType.Grid;
            Work.SetSource(Entries, Type);
            Model = (IOperableViewViewModel) View.DataContext!;
            Items = Model.View.ToArray();
            Host = new() { Content = (object?) page ?? Work };
            Origin = Host.Shell.Pages.Single();
            if (launcher is not null)
            {
                _launcherWindowImpl = new LauncherWindowImpl(PlatformManager.CreateWindow(), launcher);
                Window = new(_launcherWindowImpl);
            }
            else
                Window = new();

            Window.Width = novel ? 360 : 1000;
            Window.Height = 800;
            Window.RequestedThemeVariant = novel ? ThemeVariant.Dark : ThemeVariant.Light;
            Window.Content = Host.Shell;

            SelectionToolBar = Work.FindControl<CommandBar>("SelectionToolBar")!;
            SelectionToggle = Work.FindControl<CommandBarToggleButton>("SelectionToggleButton")!;
            Save = Work.FindControl<CommandBarButton>("SaveAllButton")!;
            OpenInBrowser = Work.FindControl<CommandBarButton>("OpenAllInBrowserButton")!;
        }

        internal static async Task<Fixture> CreateAsync(
            bool novel,
            string directory,
            int count = 3,
            bool embedded = false,
            ILauncher? launcher = null,
            int expiresIn = 3600,
            bool autoCompleteNovelContent = true)
        {
            var fixture = new Fixture(novel, directory, count, embedded, launcher, expiresIn, autoCompleteNovelContent);
            await App.AppViewModel.HistoryPersistHelper.RestoreTask;
            await fixture.LoginAsync(900701);
            fixture.Window.Show();
            await fixture.RenderAsync();
            Assert.AreSame(fixture.Origin, fixture.Host.Shell.SelectedPage);
            Assert.IsTrue(fixture.Work.IsLoaded);
            fixture.Model.IsSelecting = true;
            await fixture.RenderAsync();
            return fixture;
        }

        internal async Task LoginAsync(long id)
        {
            _userId = id;
            await App.AppViewModel.MakoClient.SetTokenAsync("fixture-work-batch-actions-" + id);
            await App.AppViewModel.MakoClient.ValidateTokenAsync();
        }

        internal void SyncModelFromView()
        {
            Model = (IOperableViewViewModel) View.DataContext!;
            Items = Model.View.ToArray();
        }

        internal async Task UseEngineAsync()
        {
            IWorkViewViewModel model = Type is SimpleWorkType.Novel ? new NovelViewViewModel() : new IllustrationViewViewModel();
            model.ResetEngine(
                Type is SimpleWorkType.Novel ? Entries.Cast<Novel>().ToAsyncEnumerable() : Entries.Cast<Illustration>().ToAsyncEnumerable(),
                itemsPerPage: Entries.Length);
            Work.SetViewModel(model);
            await RenderAsync();
            await UntilAsync(() => model.View.Count == Entries.Length);
            Model = model;
            Items = model.View.ToArray();
            Model.IsSelecting = true;
            await RenderAsync();
        }

        internal void Select(params int[] indices)
        {
            var list = View.FindControl<WorkListBox>("WorkListBox")!;
            list.Selection.Clear();
            foreach (var index in indices)
                list.Selection.Select(index);
        }

        internal void CompletePendingNovelContent()
        {
            foreach (var (id, tcs) in _pendingNovelContent)
                _ = tcs.TrySetResult(NovelReaderFixture.Html(id, "Fixture novel text " + id));
        }

        internal int PendingNovelContentCount => _pendingNovelContent.Count;

        internal void PressKey(Key key, PhysicalKey physical)
        {
            if (_launcherWindowImpl is not null)
                _launcherWindowImpl.SendKey(key, physical);
            else
                Press(Window, key, physical);
        }

        internal async Task RenderAsync()
        {
            Window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
            await Task.Delay(80);
            Window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        }

        internal Task ActivateAsync(CommandBarButton button) => ActivateButtonAsync(button);

        internal async Task ActivateButtonAsync(Button button)
        {
            if (button is CommandBarButton { IsInOverflow: true })
            {
                if (!SelectionToolBar.IsOpen)
                {
                    var overflow = SelectionToolBar.GetVisualDescendants().OfType<Button>().Single(control => control.Name is "PART_OverflowButton");
                    Assert.IsTrue(overflow.Focus(NavigationMethod.Tab), "Selection toolbar overflow button must be focusable.");
                    PressKey(Key.Enter, PhysicalKey.Enter);
                    await RenderAsync();
                    Assert.IsTrue(SelectionToolBar.IsOpen, "Enter must open the selection toolbar overflow menu.");
                }
            }

            Assert.IsTrue(button.IsEffectivelyVisible && button.IsEffectivelyEnabled && button.Focus(NavigationMethod.Tab),
                $"Command button {button.Name ?? button.Content?.ToString()} must be visible, enabled and focusable.");
            PressKey(Key.Enter, PhysicalKey.Enter);
            await RenderAsync();
        }

        internal void AssertRestoredFocus(CommandBarButton target)
        {
            var focused = Window.FocusManager?.GetFocusedElement() as Control;
            Assert.IsNotNull(focused);
            Assert.IsTrue(focused.IsEffectivelyVisible && focused.IsEffectivelyEnabled && TopLevel.GetTopLevel(focused) == Window);
            if (target.IsEffectivelyVisible && target.IsEffectivelyEnabled)
                Assert.AreSame(target, focused, $"Visible enabled target must receive restored focus: {target.Name}.");
            else
            {
                Assert.IsFalse(SelectionToolBar.IsOpen, "SelectionToolBar overflow must be closed when falling back.");
                Assert.AreSame(SelectionToggle, focused, "Hidden or disabled target must fall back to SelectionToggleButton.");
            }
        }

        public async ValueTask DisposeAsync()
        {
            CompletePendingNovelContent();
            var manager = App.AppViewModel.HistoryPersistHelper.DownloadManager;
            if (manager.QueuedTasks.Count > 0)
            {
                await UntilAsync(() => manager.QueuedTasks.All(t => t.CurrentState is DownloadState.Completed or DownloadState.Error or DownloadState.Cancelled));
                manager.ClearTasks();
            }

            Window.Close();
            await Dispatcher.UIThread.InvokeAsync(() => { });
            File.WriteAllLines(Path.Combine(_directory, "offline-requests.txt"), Http.RequestLog);
            Assert.IsTrue(Http.UnexpectedRequests.IsEmpty, string.Join(", ", Http.UnexpectedRequests));
            Http.Dispose();
        }

        internal static IArtworkInfo Sample(bool novel, int index, long userId = 900007) => novel
            ? Novel.CreateDefault() with
            {
                Id = 984001 + index,
                Title = "Batch novel " + index,
                User = UserInfo.CreateDefault() with { Id = userId, Name = "Fixture author" },
                ThumbnailUrls = new() { Medium = ImageUri, SquareMedium = ImageUri, Large = ImageUri }
            }
            : Illustration.CreateDefault() with
            {
                Id = 984001 + index,
                Title = "Batch illustration " + index,
                Type = IllustrationType.Illustration,
                Width = 600,
                Height = 400,
                PageCount = 1,
                Visible = true,
                SanityLevel = 2,
                User = UserInfo.CreateDefault() with { Id = userId, Name = "Fixture author" },
                ThumbnailUrls = new() { Medium = ImageUri, SquareMedium = ImageUri, Large = ImageUri },
                MetaSinglePage = new() { OriginalImageUrl = ImageUri }
            };
    }

    private sealed class LauncherWindowImpl(IWindowImpl inner, ILauncher? launcher) : IWindowImpl
    {
        private IInputRoot? _inputRoot;

        internal void SendKey(Key key, PhysicalKey physicalKey)
        {
            var keyboard = AvaloniaLocator.Current.GetRequiredService<IKeyboardDevice>();
            var inputRoot = _inputRoot ?? throw new InvalidOperationException("Window input root has not been initialized.");
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
            inner.Input?.Invoke(new RawKeyEventArgs(keyboard, (ulong) Environment.TickCount64, inputRoot, RawKeyEventType.KeyDown, key, RawInputModifiers.None, physicalKey, null, KeyDeviceType.Keyboard));
            inner.Input?.Invoke(new RawKeyEventArgs(keyboard, (ulong) Environment.TickCount64, inputRoot, RawKeyEventType.KeyUp, key, RawInputModifiers.None, physicalKey, null, KeyDeviceType.Keyboard));
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        }

        public object? TryGetFeature(Type featureType) =>
            featureType == typeof(ILauncher) ? launcher : inner.TryGetFeature(featureType);

        public void SetInputRoot(IInputRoot inputRoot)
        {
            _inputRoot = inputRoot;
            inner.SetInputRoot(inputRoot);
        }

        public WindowState WindowState { get => inner.WindowState; set => inner.WindowState = value; }
        public bool WindowStateGetterIsUsable => inner.WindowStateGetterIsUsable;
        public Action<WindowState>? WindowStateChanged { get => inner.WindowStateChanged; set => inner.WindowStateChanged = value; }
        public Action? GotInputWhenDisabled { get => inner.GotInputWhenDisabled; set => inner.GotInputWhenDisabled = value; }
        public Func<WindowCloseReason, bool>? Closing { get => inner.Closing; set => inner.Closing = value; }
        public bool IsClientAreaExtendedToDecorations => inner.IsClientAreaExtendedToDecorations;
        public Action<bool>? ExtendClientAreaToDecorationsChanged { get => inner.ExtendClientAreaToDecorationsChanged; set => inner.ExtendClientAreaToDecorationsChanged = value; }
        public bool NeedsManagedDecorations => inner.NeedsManagedDecorations;
        public PlatformRequestedDrawnDecoration RequestedDrawnDecorations => inner.RequestedDrawnDecorations;
        public Action? DrawnDecorationsRequestChanged { get => inner.DrawnDecorationsRequestChanged; set => inner.DrawnDecorationsRequestChanged = value; }
        public Thickness ExtendedMargins => inner.ExtendedMargins;
        public Thickness OffScreenMargin => inner.OffScreenMargin;
        public PlatformAllowedWindowActions AllowedWindowActions => inner.AllowedWindowActions;
        public Action<PlatformAllowedWindowActions>? AllowedWindowActionsChanged { get => inner.AllowedWindowActionsChanged; set => inner.AllowedWindowActionsChanged = value; }
        public Size? FrameSize => inner.FrameSize;
        public PixelPoint Position => inner.Position;
        public Action<PixelPoint>? PositionChanged { get => inner.PositionChanged; set => inner.PositionChanged = value; }
        public Action? Deactivated { get => inner.Deactivated; set => inner.Deactivated = value; }
        public Action? Activated { get => inner.Activated; set => inner.Activated = value; }
        public Size MaxAutoSizeHint => inner.MaxAutoSizeHint;
        public double DesktopScaling => inner.DesktopScaling;
        public IPlatformHandle? Handle => inner.Handle;
        public Size ClientSize => inner.ClientSize;
        public double RenderScaling => inner.RenderScaling;
        public IPlatformRenderSurface[] Surfaces => inner.Surfaces;
        public Action<RawInputEventArgs>? Input { get => inner.Input; set => inner.Input = value; }
        public Action<Rect>? Paint { get => inner.Paint; set => inner.Paint = value; }
        public Action<Size, WindowResizeReason>? Resized { get => inner.Resized; set => inner.Resized = value; }
        public Action<double>? ScalingChanged { get => inner.ScalingChanged; set => inner.ScalingChanged = value; }
        public Action<WindowTransparencyLevel>? TransparencyLevelChanged { get => inner.TransparencyLevelChanged; set => inner.TransparencyLevelChanged = value; }
        public object? PlatformSpecificSceneInfo => inner.PlatformSpecificSceneInfo;
        public Action<object?>? PlatformSpecificSceneInfoChanged { get => inner.PlatformSpecificSceneInfoChanged; set => inner.PlatformSpecificSceneInfoChanged = value; }
        public Compositor Compositor => inner.Compositor;
        public Action? Closed { get => inner.Closed; set => inner.Closed = value; }
        public Action? LostFocus { get => inner.LostFocus; set => inner.LostFocus = value; }
        public WindowTransparencyLevel TransparencyLevel => inner.TransparencyLevel;
        public AcrylicPlatformCompensationLevels AcrylicCompensationLevels => inner.AcrylicCompensationLevels;
        public void SetTitle(string? title) => inner.SetTitle(title);
        public void SetParent(IWindowImpl? parent) => inner.SetParent(parent);
        public void SetEnabled(bool enable) => inner.SetEnabled(enable);
        public void SetWindowDecorations(WindowDecorations enabled) => inner.SetWindowDecorations(enabled);
        public void SetIcon(IWindowIconImpl? icon) => inner.SetIcon(icon);
        public void ShowTaskbarIcon(bool value) => inner.ShowTaskbarIcon(value);
        public void CanResize(bool value) => inner.CanResize(value);
        public void SetCanMinimize(bool value) => inner.SetCanMinimize(value);
        public void SetCanMaximize(bool value) => inner.SetCanMaximize(value);
        public void BeginMoveDrag(PointerPressedEventArgs e) => inner.BeginMoveDrag(e);
        public void BeginResizeDrag(WindowEdge edge, PointerPressedEventArgs e) => inner.BeginResizeDrag(edge, e);
        public void Resize(Size clientSize, WindowResizeReason reason = WindowResizeReason.Application) => inner.Resize(clientSize, reason);
        public void Move(PixelPoint point) => inner.Move(point);
        public void SetMinMaxSize(Size minSize, Size maxSize) => inner.SetMinMaxSize(minSize, maxSize);
        public void SetExtendClientAreaToDecorationsHint(bool extendIntoClientAreaHint) => inner.SetExtendClientAreaToDecorationsHint(extendIntoClientAreaHint);
        public void SetExtendClientAreaTitleBarHeightHint(double titleBarHeight) => inner.SetExtendClientAreaTitleBarHeightHint(titleBarHeight);
        public void SetShadowExtents(Thickness extents) => inner.SetShadowExtents(extents);
        public void Show(bool activate, bool isDialog) => inner.Show(activate, isDialog);
        public void Hide() => inner.Hide();
        public void Activate() => inner.Activate();
        public void SetTopmost(bool value) => inner.SetTopmost(value);
        public Point PointToClient(PixelPoint point) => inner.PointToClient(point);
        public PixelPoint PointToScreen(Point point) => inner.PointToScreen(point);
        public void SetCursor(ICursorImpl? cursor) => inner.SetCursor(cursor);
        public IPopupImpl? CreatePopup() => inner.CreatePopup();
        public void SetTransparencyLevelHint(IReadOnlyList<WindowTransparencyLevel> transparencyLevels) => inner.SetTransparencyLevelHint(transparencyLevels);
        public void SetFrameThemeVariant(PlatformThemeVariant? themeVariant) => inner.SetFrameThemeVariant(themeVariant);
        public void Dispose() => inner.Dispose();
    }
}
