// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.Linq;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Pixeval.Collections;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.ViewModels;

namespace Pixeval.Views.Capability;

public partial class SpotlightPage : IconContentPage
{
    private sealed record CategoryOption(string? Category)
    {
        public override string ToString() => Category ?? I18NManager.GetResource(MiscResources.TagName.All);
    }

    private ObservableCollection<SpotlightItemViewModel>? _source;
    private IFilter<SpotlightItemViewModel>? _filter;
    private bool _updateQueued;

    public SpotlightPage() : this(null)
    {
    }

    public SpotlightPage(SpotlightViewViewModel? viewModel)
    {
        InitializeComponent();
        if (viewModel is not null)
            SpotlightView.SetViewModel(viewModel);
        else if (SpotlightView.DataContext is SpotlightViewViewModel vm)
            vm.ResetEngine(App.AppViewModel.MakoClient.Spotlight(), static (spotlight, _) => new(spotlight));
    }

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        if (SpotlightView.DataContext is SpotlightViewViewModel vm)
        {
            _source = vm.Source;
            _source.CollectionChanged += OnSourceChanged;
            UpdateCategories();
        }
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        if (_source is not null)
            _source.CollectionChanged -= OnSourceChanged;
        _source = null;
        base.OnUnloaded(e);
    }

    private void OnSourceChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        if (_updateQueued)
            return;

        _updateQueued = true;
        Dispatcher.UIThread.Post(UpdateCategories);
    }

    private void UpdateCategories()
    {
        _updateQueued = false;
        if (_source is null)
            return;

        CategoryOption[] categories = [new(null), .. _source.Select(item => item.Entry.SubcategoryLabel)
            .Where(label => !string.IsNullOrWhiteSpace(label)).Distinct().Order(StringComparer.CurrentCulture)
            .Select(label => new CategoryOption(label))];
        if (!CategoryMenu.ItemsSource.Cast<CategoryOption>().SequenceEqual(categories))
            CategoryMenu.ItemsSource = categories;
    }

    private void Refresh(object? sender, RoutedEventArgs e) =>
        (SpotlightView.DataContext as SpotlightViewViewModel)?.ResetEngine(
            App.AppViewModel.MakoClient.Spotlight(), static (spotlight, _) => new(spotlight));

    private void OnCategoryChanged(EntryFilterMenu sender, EventArgs e)
    {
        if (SpotlightView.DataContext is not SpotlightViewViewModel vm)
            return;

        using var update = vm.View.DeferFiltersChange();
        if (_filter is not null)
            vm.View.Filters.Remove(_filter);
        _filter = null;
        if (sender.SelectedValue is CategoryOption { Category: { } category })
        {
            _filter = IFilter<SpotlightItemViewModel>.Create(item => item.Entry.SubcategoryLabel == category, false);
            vm.View.Filters.Add(_filter);
        }
    }
}
