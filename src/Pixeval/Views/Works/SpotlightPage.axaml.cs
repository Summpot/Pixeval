// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using Pixeval.Pixiv;
using Pixeval.Mako;
using Pixeval.Utilities;
using Pixeval.ViewModels;

namespace Pixeval.Views.Works;

public partial class SpotlightPage : IconContentPage
{
    private readonly MakoClient _client;

    public SpotlightPage(MakoClient client) : this(null, client)
    {
    }

    public SpotlightPage(SpotlightViewViewModel? viewModel, MakoClient client)
    {
        _client = client;
        InitializeComponent();
        if (viewModel is not null)
            SpotlightView.SetViewModel(viewModel);
        else
        {
            ChangeSource();
        }
    }

    private void Refresh(object? sender, Avalonia.Interactivity.RoutedEventArgs e) => ChangeSource();

    private void OnCategoryChanged(Pixeval.Controls.EntryFilterMenu menu, System.EventArgs args) => ChangeSource();

    private void ChangeSource()
    {
        ResetSource(_client.Spotlight(CategoryMenu.SelectedValue is SpotlightCategory category ? category : SpotlightCategory.All));
    }

    private void ResetSource(IAsyncEnumerable<SpotlightArticle> fetchEngine) =>
        (SpotlightView.DataContext as SpotlightViewViewModel)?.ResetSource(fetchEngine);
}
