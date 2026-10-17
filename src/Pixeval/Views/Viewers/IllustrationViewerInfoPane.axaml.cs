// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Metadata;
using Avalonia.Input;
using Avalonia.Interactivity;
using Pixeval.Controls;
using Pixeval.Localization;
using Pixeval.Pixiv;
using Pixeval.Mako;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Viewers;
using Pixeval.Views.Works;

namespace Pixeval.Views.Viewers;

[PseudoClasses(":docked", ":locked")]
public partial class IllustrationViewerInfoPane : UserControl
{
    private IllustrationViewerPageViewModel? ViewModel => DataContext as IllustrationViewerPageViewModel;
    private Illustration? _bookmarkTarget;
    private CancellationTokenSource? _bookmarkLifetime;

    public static readonly StyledProperty<bool> IsDockedProperty = AvaloniaProperty.Register<IllustrationViewerInfoPane, bool>(
        nameof(IsDocked));

    public static readonly StyledProperty<bool> IsLockedProperty = AvaloniaProperty.Register<IllustrationViewerInfoPane, bool>(
        nameof(IsLocked));

    public bool IsDocked
    {
        get => GetValue(IsDockedProperty);
        set => SetValue(IsDockedProperty, value);
    }

    public bool IsLocked
    {
        get => GetValue(IsLockedProperty);
        set => SetValue(IsLockedProperty, value);
    }

    public IllustrationViewerInfoPane()
    {
        InitializeComponent();
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == IsDockedProperty)
            PseudoClasses.Set(":docked", IsDocked);
        if (change.Property == IsLockedProperty)
            PseudoClasses.Set(":locked", IsLocked);
    }

    private void AddToBookmarkButton_OnRightClick(object? sender, ContextRequestedEventArgs e) =>
        this.RunInteraction(() => AddToBookmarkButton_OnRightClickAsync(sender, e));

    private async Task AddToBookmarkButton_OnRightClickAsync(object? sender, ContextRequestedEventArgs e)
    {
        if (!IsLoaded || sender is not Control anchor
            || ViewModel?.CurrentIllustration is not Illustration target)
            return;

        e.Handled = true;
        CancelBookmark();
        _bookmarkTarget = target;
        _bookmarkLifetime = new();
        var token = _bookmarkLifetime.Token;
        await BookmarkTagSelectorFlyoutHelper.ShowAsync(
            anchor,
            SimpleWorkKind.Illustration,
            target.Id,
            async selection =>
            {
                if (token.IsCancellationRequested)
                    return;
                await AddToBookmarkAsync(selection);
            },
            PlacementMode.TopEdgeAlignedRight,
            token);
    }

    private async Task AddToBookmarkAsync((bool IsPrivate, IReadOnlyList<string>? Tags) e)
    {
        if (ViewModel?.CurrentIllustration is not IWorkEntry current)
            return;

        await this.GetRequiredUiService<WorkCommands>().AddToBookmarkCommand.ExecuteAsync(new BookmarkRequest(current, e.IsPrivate, e.Tags));
        this.Notifications.ShowSuccess(
            Strings.MiscAddedToBookmark());
    }

    private void CancelBookmark()
    {
        _bookmarkTarget = null;
        _bookmarkLifetime?.Cancel();
        _bookmarkLifetime?.Dispose();
        _bookmarkLifetime = null;
    }

    protected override void OnDataContextChanged(EventArgs e)
    {
        CancelBookmark();
        base.OnDataContextChanged(e);
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        CancelBookmark();
        base.OnUnloaded(e);
    }

    private void ChevronButtonClicked(object? sender, RoutedEventArgs e)
    {
        IsDocked = !IsDocked;
    }
}
