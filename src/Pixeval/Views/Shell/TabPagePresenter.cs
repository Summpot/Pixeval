// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using Avalonia;
using Avalonia.Controls;
using Avalonia.VisualTree;

namespace Pixeval.Views.Shell;

internal sealed class TabPagePresenter : Decorator
{
    // Tab switches preserve the subtree. Keep interaction lifetimes tied to the selected tab,
    // including for nested controls, and release the old presenter when moving between windows.
    public static void ObserveActivity(Control control, Action? shown, Action hidden)
    {
        TabPagePresenter? presenter = null;
        var active = false;
        control.Loaded += (_, _) =>
        {
            presenter = control.FindAncestorOfType<TabPagePresenter>();
            if (presenter is not null)
                presenter.PropertyChanged += OnPresenterChanged;
            Update(presenter?.IsVisible ?? true);
        };
        control.Unloaded += (_, _) =>
        {
            if (presenter is not null)
                presenter.PropertyChanged -= OnPresenterChanged;
            presenter = null;
            Update(false);
        };

        void OnPresenterChanged(object? sender, AvaloniaPropertyChangedEventArgs e)
        {
            if (e.Property == IsVisibleProperty)
                Update(e.GetNewValue<bool>());
        }

        void Update(bool visible)
        {
            if (active == visible)
                return;
            active = visible;
            if (visible)
                shown?.Invoke();
            else
                hidden();
        }
    }
}
