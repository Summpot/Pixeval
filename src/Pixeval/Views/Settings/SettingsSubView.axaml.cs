// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using AutoSettingsPage.Models;
using Avalonia.Controls;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;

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
        Icon = new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(group.Icon) };
        Header = group.Header;
        ItemsControl.ItemsSource = group;
    }
}
