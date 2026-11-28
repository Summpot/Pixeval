// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Interactivity;
using Material3Expressive.Components;

namespace Pixeval.Views.Search;

public partial class SearchPage : IconContentPage
{

    public static readonly FuncValueConverter<SimpleWorkKind, bool> IsIllustration = new(type => type == SimpleWorkKind.Illustration);
    public static readonly FuncValueConverter<SimpleWorkKind, bool> IsNovel = new(type => type == SimpleWorkKind.Novel);

    private CancellationTokenSource? _sheetLifetime;
    public SearchPage() => InitializeComponent();

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        (DataContext as SearchPageViewModel)?.UpdateSearchCompletions(Query.Text);
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _sheetLifetime?.Cancel();
        (DataContext as SearchPageViewModel)?.SuspendCompletions();
        base.OnUnloaded(e);
    }

    private void SelectTrendingType(object? sender, RoutedEventArgs e)
    {
        if (sender is FilterChip { Tag: SimpleWorkKind type } && DataContext is SearchPageViewModel vm)
            vm.SelectedTrendingTagsType = type;
    }

    private void SubmitSearch(object? sender, RoutedEventArgs e)
    {
        CollapseSearch();
        (DataContext as SearchPageViewModel)?.Search();
    }

    private async void OpenAdvancedOptions(object? sender, RoutedEventArgs e)
    {
        if (DataContext is not SearchPageViewModel vm)
            return;
        var sheet = new SearchOptionsSheet { DataContext = vm };
        sheet.Submit.Click += (_, _) => vm.Search(true);
        await ShowSheetAsync(Strings.SearchAdvancedOptionsHeader(), sheet);
    }

    private async void OpenImageSearch(object? sender, RoutedEventArgs e)
    {
        var page = new SauceNaoSearchPage();
        try
        {
            await ShowSheetAsync(Strings.SearchAdvancedOptionsSauceNaoTab(), page);
        }
        finally
        {
            (page.DataContext as SauceNaoSearchPageViewModel)?.Dispose();
        }
    }

    private async Task ShowSheetAsync(string titleKey, Control content)
    {
        if (_sheetLifetime is not null || TopLevel.GetTopLevel(this)?.ViewContainer is not { } container)
            return;
        CollapseSearch();
        using var lifetime = new CancellationTokenSource();
        _sheetLifetime = lifetime;
        try
        {
            await container.ShowReadingSheetAsync(titleKey, content, lifetime.Token, showCloseButton: content is not SearchOptionsSheet);
        }
        finally
        {
            _sheetLifetime = null;
        }
    }

    private async void CollapseSearch()
    {
        try { if (SearchPopup.State is { } state) await state.AnimateToCollapsedAsync(); }
        catch (OperationCanceledException) { }
    }

    private void OnSuggestionKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Key == Key.Down && Query.IsFocused && Suggestions.ItemCount > 0)
            e.Handled = TopLevel.GetTopLevel(this)?.FocusManager?.TryMoveFocus(NavigationDirection.Down) == true;
    }

    private void ChooseSuggestion(object? sender, RoutedEventArgs e)
    {
        if (sender is not ListItem { DataContext: SearchCompletionItem suggestion } ||
            DataContext is not SearchPageViewModel model || !model.CommitCompletion(suggestion))
            return;

        if (suggestion.Kind != SearchCompletionKind.Tag)
            CollapseSearch();
        Query.Focus();
    }

    private void QueryChanged(object? sender, TextChangedEventArgs e)
    {
        if (IsLoaded)
        {
            (DataContext as SearchPageViewModel)?.UpdateSearchCompletions(Query.Text);
        }
    }

}
