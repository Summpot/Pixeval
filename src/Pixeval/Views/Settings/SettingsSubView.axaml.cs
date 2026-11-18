// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using AutoSettingsPage.Models;
using Avalonia.Controls;
using FluentIcons.Avalonia;
using FluentIcons.Common;
using Pixeval.Config;

namespace Pixeval.Views.Settings;

public partial class SettingsSubView : ContentPage
{
    public SettingsSubView()
    {
        LocalSettingsEntryHelper.Initialize();
        InitializeComponent();
    }

    public SettingsSubView(ISettingsGroup group) : this()
    {
        SetGroup(group);
    }

    public void SetGroup(ISettingsGroup group)
    {
        Icon = new SymbolIcon
        {
            Symbol = group.Icon,
            FontSize = 16,
            IconVariant = IconVariant.Color
        };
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
