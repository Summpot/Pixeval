// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using Microsoft.Extensions.DependencyInjection;
using Avalonia.Controls;
using Pixeval.Controls;
using Pixeval.ViewModels.Viewers;

namespace Pixeval.Views.Viewers;

public partial class NovelReaderSheet : UserControl
{
    private readonly NovelDownloadFormatSettingsEntry _format = new(App.AppViewModel.AppSettings.DownloadSettings.DownloadFormats, App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>());

    public NovelReaderSheet() => InitializeComponent();

    internal NovelReaderSheet(NovelViewerPageViewModel reader, int section) : this()
    {
        DataContext = reader;
        ExportFormat.ItemsSource = _format.EnumItems;
        ExportFormat.SelectedValue = _format.Value;
        TypographySettings.Content = reader.ReadingSettings;
        Sections.SelectedIndex = section;
    }

    internal void ReleaseSettings() => TypographySettings.Content = null;

    private void OnFormatChanged(EntryFilterMenu sender, EventArgs e)
    {
        if (sender.SelectedValue is not { } format || Equals(format, _format.Value))
            return;
        _format.Value = format;
        AppInfo.SaveAppSettings(App.AppViewModel.AppSettings);
    }
}
