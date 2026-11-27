// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using Avalonia.Controls;
using Avalonia.Interactivity;

namespace Pixeval.Views.Entry;

public partial class UserContainer : UserControl
{
    public event EventHandler<RoutedEventArgs>? RefreshRequested;

    public Avalonia.Controls.Controls Filters => ExtraCommandsBar.Children;

    public UserContainer() => InitializeComponent();

    private void RefreshButton_OnClick(object? sender, RoutedEventArgs e) => RefreshRequested?.Invoke(sender, e);
}
