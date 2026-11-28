// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Mako.Global.Enum;
using Misaki;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Viewers;

namespace Pixeval.Views.Viewers;

public partial class WorkSeriesInfoPane : UserControl
{
    public static readonly StyledProperty<WorkSeriesInfoViewModel?> SeriesProperty =
        AvaloniaProperty.Register<WorkSeriesInfoPane, WorkSeriesInfoViewModel?>(nameof(Series));

    public WorkSeriesInfoViewModel? Series
    {
        get => GetValue(SeriesProperty);
        set => SetValue(SeriesProperty, value);
    }

    public WorkSeriesInfoPane() => InitializeComponent();

    private void OpenSeriesButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (Series is not { } viewModel
            || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        viewContainer.CreateSeriesPage(viewModel.WorkType, viewModel.Id);
    }

    private void NavigationButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (Series is not { } viewModel
            || sender is not Control { Tag: WorkSeriesNavigationViewModel navigation }
            || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        if (viewModel.WorkType is SimpleWorkType.Novel)
            viewContainer.CreateNovelPage(navigation.Id);
        else if (navigation.Illustration is { } illustration)
            viewContainer.CreateIllustrationPage(new IllustrationItemViewModel(illustration));
        else
            viewContainer.CreateIllustrationPage(
                navigation.Id.ToString(),
                IPlatformInfo.Pixiv);
    }
}
