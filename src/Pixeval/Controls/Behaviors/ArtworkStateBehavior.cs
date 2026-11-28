// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.ComponentModel;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Controls;

public static class ArtworkStateBehavior
{
    public static readonly AttachedProperty<bool> TrackBookmarkProperty =
        AvaloniaProperty.RegisterAttached<Control, bool>(
            "TrackBookmark",
            typeof(ArtworkStateBehavior));

    public static readonly AttachedProperty<bool> TrackWatchLaterProperty =
        AvaloniaProperty.RegisterAttached<Control, bool>(
            "TrackWatchLater",
            typeof(ArtworkStateBehavior));

    private static readonly AttachedProperty<IDisposable?> BookmarkTrackerProperty =
        AvaloniaProperty.RegisterAttached<Control, IDisposable?>(
            "BookmarkTracker",
            typeof(ArtworkStateBehavior));

    private static readonly AttachedProperty<IDisposable?> WatchLaterTrackerProperty =
        AvaloniaProperty.RegisterAttached<Control, IDisposable?>(
            "WatchLaterTracker",
            typeof(ArtworkStateBehavior));

    static ArtworkStateBehavior()
    {
        Button.CommandParameterProperty.Changed.AddClassHandler<IconToggleButton>((button, _) =>
        {
            if (GetTrackBookmark(button))
                BindBookmark(button);
            if (GetTrackWatchLater(button))
                BindWatchLater(button);
        });
        TrackBookmarkProperty.Changed.AddClassHandler<Control>(OnTrackBookmarkChanged);
        TrackWatchLaterProperty.Changed.AddClassHandler<Control>(OnTrackWatchLaterChanged);
    }

    public static bool GetTrackBookmark(Control element) => element.GetValue(TrackBookmarkProperty);
    public static void SetTrackBookmark(Control element, bool value) => element.SetValue(TrackBookmarkProperty, value);

    public static bool GetTrackWatchLater(Control element) => element.GetValue(TrackWatchLaterProperty);
    public static void SetTrackWatchLater(Control element, bool value) => element.SetValue(TrackWatchLaterProperty, value);

    private static void OnTrackBookmarkChanged(Control control, AvaloniaPropertyChangedEventArgs args)
    {
        if (args.NewValue is true)
        {
            control.DataContextChanged += Control_OnBookmarkDataContextChanged;
            control.Unloaded += Control_OnBookmarkUnloaded;
            control.Loaded += Control_OnBookmarkLoaded;
            BindBookmark(control);
        }
        else
        {
            control.DataContextChanged -= Control_OnBookmarkDataContextChanged;
            control.Unloaded -= Control_OnBookmarkUnloaded;
            control.Loaded -= Control_OnBookmarkLoaded;
            UnbindBookmark(control);
        }
    }

    private static void Control_OnBookmarkDataContextChanged(object? sender, EventArgs e)
    {
        if (sender is Control control)
            BindBookmark(control);
    }

    private static void Control_OnBookmarkUnloaded(object? sender, RoutedEventArgs e)
    {
        if (sender is Control control)
            UnbindBookmark(control);
    }

    private static void Control_OnBookmarkLoaded(object? sender, RoutedEventArgs e)
    {
        if (sender is Control control)
            BindBookmark(control);
    }

    private static void BindBookmark(Control control)
    {
        UnbindBookmark(control);

        if ((control is IconToggleButton button ? button.CommandParameter : control.DataContext) is not { } artwork)
            return;

        var state = ArtworkUiStateStore.GetOrCreate(artwork);

        if (control is IconToggleButton heartButton)
        {
            heartButton.IsChecked = (state.BookmarkState & HeartButtonState.Checked) != 0;

            void OnStateChanged(object? _, PropertyChangedEventArgs e)
            {
                if (e.PropertyName == nameof(ArtworkUiState.BookmarkState))
                    heartButton.IsChecked = (state.BookmarkState & HeartButtonState.Checked) != 0;
            }

            state.PropertyChanged += OnStateChanged;
            control.SetValue(BookmarkTrackerProperty, new ActionDisposable(() => state.PropertyChanged -= OnStateChanged));
        }
        else if (control is MenuItem menuItem && control.GetUiService<WorkCommands>() is { } commands)
        {
            menuItem.Command = commands.BookmarkCommand;
            menuItem.CommandParameter = artwork;
            UpdateBookmarkIcon(menuItem, state.BookmarkState);

            void OnStateChanged(object? _, PropertyChangedEventArgs e)
            {
                if (e.PropertyName == nameof(ArtworkUiState.BookmarkState))
                    UpdateBookmarkIcon(menuItem, state.BookmarkState);
            }

            state.PropertyChanged += OnStateChanged;
            control.SetValue(BookmarkTrackerProperty, new ActionDisposable(() => state.PropertyChanged -= OnStateChanged));
        }
    }

    private static void UnbindBookmark(Control control)
    {
        if (control.GetValue(BookmarkTrackerProperty) is { } disposable)
        {
            disposable.Dispose();
            control.SetValue(BookmarkTrackerProperty, null);
        }
    }

    private static void UpdateBookmarkIcon(MenuItem menuItem, HeartButtonState state)
    {
        if (menuItem.Icon is MaterialSymbol icon)
        {
            icon.Fill = (state & HeartButtonState.Checked) is not 0 ? 1 : 0;
        }
    }

    private static void OnTrackWatchLaterChanged(Control control, AvaloniaPropertyChangedEventArgs args)
    {
        if (args.NewValue is true)
        {
            control.DataContextChanged += Control_OnWatchLaterDataContextChanged;
            control.Unloaded += Control_OnWatchLaterUnloaded;
            control.Loaded += Control_OnWatchLaterLoaded;
            BindWatchLater(control);
        }
        else
        {
            control.DataContextChanged -= Control_OnWatchLaterDataContextChanged;
            control.Unloaded -= Control_OnWatchLaterUnloaded;
            control.Loaded -= Control_OnWatchLaterLoaded;
            UnbindWatchLater(control);
        }
    }

    private static void Control_OnWatchLaterDataContextChanged(object? sender, EventArgs e)
    {
        if (sender is Control control)
            BindWatchLater(control);
    }

    private static void Control_OnWatchLaterUnloaded(object? sender, RoutedEventArgs e)
    {
        if (sender is Control control)
            UnbindWatchLater(control);
    }

    private static void Control_OnWatchLaterLoaded(object? sender, RoutedEventArgs e)
    {
        if (sender is Control control)
            BindWatchLater(control);
    }

    private static void BindWatchLater(Control control)
    {
        UnbindWatchLater(control);

        if ((control is IconToggleButton button ? button.CommandParameter : control.DataContext) is not { } artwork)
            return;

        var state = ArtworkUiStateStore.GetOrCreate(artwork);

        if (control is IconToggleButton toggle)
        {
            toggle.IsChecked = state.IsInWatchLater;

            void OnStateChanged(object? _, PropertyChangedEventArgs e)
            {
                if (e.PropertyName == nameof(ArtworkUiState.IsInWatchLater))
                    toggle.IsChecked = state.IsInWatchLater;
            }

            state.PropertyChanged += OnStateChanged;
            control.SetValue(WatchLaterTrackerProperty, new ActionDisposable(() => state.PropertyChanged -= OnStateChanged));
        }
        else if (control is MenuItem menuItem && control.GetUiService<WorkCommands>() is { } commands)
        {
            menuItem.Command = commands.AddToWatchLaterCommand;
            menuItem.CommandParameter = artwork;
            UpdateWatchLaterIcon(menuItem, state.IsInWatchLater);

            void OnStateChanged(object? _, PropertyChangedEventArgs e)
            {
                if (e.PropertyName == nameof(ArtworkUiState.IsInWatchLater))
                    UpdateWatchLaterIcon(menuItem, state.IsInWatchLater);
            }

            state.PropertyChanged += OnStateChanged;
            control.SetValue(WatchLaterTrackerProperty, new ActionDisposable(() => state.PropertyChanged -= OnStateChanged));
        }
    }

    private static void UnbindWatchLater(Control control)
    {
        if (control.GetValue(WatchLaterTrackerProperty) is { } disposable)
        {
            disposable.Dispose();
            control.SetValue(WatchLaterTrackerProperty, null);
        }
    }

    private static void UpdateWatchLaterIcon(MenuItem menuItem, bool isInWatchLater)
    {
        if (menuItem.Icon is MaterialSymbol icon)
        {
            icon.Fill = isInWatchLater ? 1 : 0;
        }
    }
}
