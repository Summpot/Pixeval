// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Pixeval.Pixiv;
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
            || this.AppNavigation is not { } navigator)
            return;

        navigator.CreateSeriesPage(viewModel.WorkKind, viewModel.Id);
    }

    private void NavigationButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (Series is not { } viewModel
            || sender is not Control { Tag: WorkSeriesNavigationViewModel navigation }
            || this.AppNavigation is not { } navigator)
            return;

        if (viewModel.WorkKind is SimpleWorkKind.Novel)
            navigator.CreateNovelPage(navigation.Id);
        else if (navigation.Illustration is { } illustration)
            navigator.CreateIllustrationPage(illustration);
        else
            navigator.CreateIllustrationPage(
                navigation.Id.ToString(),
                PlatformConstants.Pixiv);
    }
}
