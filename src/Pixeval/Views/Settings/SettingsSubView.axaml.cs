// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using AutoSettingsPage.Models;
using Avalonia.Controls;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;

namespace Pixeval.Views.Settings;

public partial class SettingsSubView : ContentPage
{
    public SettingsSubView() => InitializeComponent();

    public SettingsSubView(ISettingsGroup group) : this()
    {
        Icon = new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(group.Icon) };
        Header = group.Header;
        ItemsControl.ItemsSource = group;
    }

    /// <inheritdoc />
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Classes.Set("narrow", e.NewSize.Width <= 480);
    }
}
