// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Interactivity;
using Avalonia.Threading;
using Mako.Global.Enum;
using Mako.Model;
using Material3Expressive.Components;
using Microsoft.Extensions.DependencyInjection;
using Misaki;
using Pixeval.I18N;
using Pixeval.Models.Database;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Search;
using Pixeval.Views.Capability;
using Pixeval.Views.Viewers;

namespace Pixeval.Views.Search;

public partial class SearchPage : IconContentPage
{
    private static readonly TimeSpan _SearchTagCompletionDelay = TimeSpan.FromSeconds(1);

    public static readonly FuncValueConverter<SimpleWorkType, bool> IsIllustration = new(type => type == SimpleWorkType.Illustration);
    public static readonly FuncValueConverter<SimpleWorkType, bool> IsNovel = new(type => type == SimpleWorkType.Novel);

    private CancellationTokenSource? _sheetLifetime;
    private CancellationTokenSource? _searchCompletionCancellationTokenSource;
    private int _searchCompletionUpdateVersion;
    private string? _searchCompletionSource;

    public SearchPage() => InitializeComponent();

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        UpdateSearchCompletions(Query.Text);
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        ++_searchCompletionUpdateVersion;
        _sheetLifetime?.Cancel();
        _searchCompletionSource = null;
        ClearSearchCompletionItems();
        base.OnUnloaded(e);
    }

    private async void CopyButton_OnClick(object? sender, RoutedEventArgs e)
    {
        var value = sender switch
        {
            Control { DataContext: SearchHistoryEntry entry } => entry.Value,
            Control { DataContext: string tag } => tag,
            _ => null
        };
        if (value is null
            || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer, Clipboard: { } clipboard })
            return;

        await clipboard.SetTextAsync(value);
        viewContainer.ShowSuccess(I18NManager.GetResource(MiscResources.Copied));
    }

    private static void AddPinnedTagButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: SearchHistoryEntry entry })
            return;

        var pinnedTags = App.AppViewModel.AppSettings.BrowsingExperienceSettings.PinnedTags;
        if (!pinnedTags.Contains(entry.Value))
            pinnedTags.Add(entry.Value);
        _ = App.AppViewModel.HistoryPersistHelper.SearchHistoryEntries.Remove(entry);
    }

    private static void UnpinButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: string tag })
            return;

        if (App.AppViewModel.AppSettings.BrowsingExperienceSettings.PinnedTags.Remove(tag))
            App.AppViewModel.HistoryPersistHelper.AddSearchHistory(tag);
    }

    private void DeleteButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: SearchHistoryEntry entry })
            return;
        _ = App.AppViewModel.HistoryPersistHelper.SearchHistoryEntries.Remove(entry);
    }

    private void TrendingTagButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: TrendingTag tag })
            return;
        if (TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;
        if (DataContext is not SearchPageViewModel viewModel)
            return;

        viewContainer.NavigateTo(new WorkSearchResultPage(tag.Tag, viewModel.SelectedTrendingTagsType));
    }

    private void SelectTrendingType(object? sender, RoutedEventArgs e)
    {
        if (sender is FilterChip { Tag: SimpleWorkType type } && DataContext is SearchPageViewModel vm)
            vm.SelectedTrendingTagsType = type;
    }

    private void SubmitSearch(object? sender, RoutedEventArgs e)
    {
        Query.IsExpanded = false;
        ExecuteSearch(Query.Text?.Trim(), false);
    }

    private async void OpenAdvancedOptions(object? sender, RoutedEventArgs e)
    {
        if (DataContext is not SearchPageViewModel vm)
            return;
        var sheet = new SearchOptionsSheet { DataContext = vm };
        sheet.Submit.Click += (_, _) => ExecuteSearch(vm.SearchText.Trim(), true);
        await ShowSheetAsync(SearchResources.AdvancedOptions.Header, sheet);
    }

    private async void OpenImageSearch(object? sender, RoutedEventArgs e)
    {
        var page = new SauceNaoSearchPage();
        try
        {
            await ShowSheetAsync(SearchResources.AdvancedOptions.SauceNaoTab, page);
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
        Query.IsExpanded = false;
        using var lifetime = new CancellationTokenSource();
        _sheetLifetime = lifetime;
        try
        {
            await container.ShowReadingSheetAsync(I18NManager.GetResource(titleKey), content, lifetime.Token);
        }
        finally
        {
            _sheetLifetime = null;
        }
    }

    private void ExpandSearch(object? sender, RoutedEventArgs e) => Query.IsExpanded = Suggestions.ItemCount > 0;

    private void OnSuggestionKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Key == Key.Escape && Query.IsExpanded)
        {
            Query.Focus();
            Query.IsExpanded = false;
            e.Handled = true;
        }
        else if (e.Key == Key.Down && Query.IsFocused && Suggestions.ItemCount > 0)
        {
            Query.IsExpanded = true;
            e.Handled = TopLevel.GetTopLevel(this)?.FocusManager?.TryMoveFocus(NavigationDirection.Down) == true;
        }
    }

    private void ChooseSuggestion(object? sender, RoutedEventArgs e)
    {
        if (sender is SuggestionChip { DataContext: SearchCompletionItem suggestion })
            CommitSearchCompletion(suggestion);
    }

    private void QueryChanged(object? sender, TextChangedEventArgs e)
    {
        if (IsLoaded)
        {
            UpdateSearchCompletions(Query.Text);
            Query.IsExpanded = Query.IsFocused && Suggestions.ItemCount > 0;
        }
    }

    private void UpdateSearchCompletions(string? text)
    {
        var source = text ?? "";
        if (string.Equals(source, _searchCompletionSource, StringComparison.Ordinal))
            return;

        _searchCompletionSource = source;
        ++_searchCompletionUpdateVersion;
        var normalized = source.Trim();
        if (normalized.Length is 0)
        {
            ClearSearchCompletionItems();
            return;
        }

        _searchCompletionCancellationTokenSource?.Cancel();
        _searchCompletionCancellationTokenSource?.Dispose();
        _searchCompletionCancellationTokenSource = new();

        var version = _searchCompletionUpdateVersion;
        var immediateSuggestions = CreateImmediateSearchCompletions(normalized);
        SetSearchCompletionItems(immediateSuggestions);
        _ = LoadTagCompletionsAsync(source, immediateSuggestions, version, _searchCompletionCancellationTokenSource.Token);
    }

    private IReadOnlyList<SearchCompletionItem> CreateImmediateSearchCompletions(string normalized)
    {
        var suggestions = new List<SearchCompletionItem>();
        if (normalized.All(char.IsDigit))
        {
            suggestions.Add(new(
                SearchCompletionKind.OpenIllustration,
                I18NManager.GetResource(SearchResources.OpenId.Illustration),
                normalized));
            suggestions.Add(new(
                SearchCompletionKind.OpenNovel,
                I18NManager.GetResource(SearchResources.OpenId.Novel),
                normalized));
            suggestions.Add(new(
                SearchCompletionKind.OpenUser,
                I18NManager.GetResource(SearchResources.OpenId.User),
                normalized));
        }

        suggestions.Add(new(
            SearchCompletionKind.SearchUser,
            I18NManager.GetResource(SearchResources.SearchUser),
            normalized));

        return suggestions;
    }

    private async Task LoadTagCompletionsAsync(
        string source,
        IReadOnlyList<SearchCompletionItem> immediateSuggestions,
        int version,
        CancellationToken token)
    {
        try
        {
            var keyword = GetLastKeyword(source);
            if (keyword.Length is 0)
                return;

            await Task.Delay(_SearchTagCompletionDelay, token).ConfigureAwait(false);
            var tags = await App.AppViewModel.MakoClient
                .GetAutoCompletionForKeyword(keyword, true, token)
                .ConfigureAwait(false);
            token.ThrowIfCancellationRequested();
            if (version != _searchCompletionUpdateVersion)
                return;

            // The current Mako endpoint logs transport failures and returns null for this result type.
            if (tags is null)
            {
                await ShowSearchCompletionErrorAsync(source, version, token).ConfigureAwait(false);
                return;
            }

            var suggestions = immediateSuggestions
                .Concat(tags.Select(tag => new SearchCompletionItem(
                    SearchCompletionKind.Tag,
                    tag.Name,
                    tag.TranslatedName)))
                .ToArray();
            await Dispatcher.UIThread.InvokeAsync(() =>
            {
                if (version == _searchCompletionUpdateVersion && string.Equals(source, Query.Text ?? "", StringComparison.Ordinal))
                    SetSearchCompletionItems(suggestions);
            });
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception exception)
        {
            App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>()
                .LogError(nameof(LoadTagCompletionsAsync), exception);
            await ShowSearchCompletionErrorAsync(source, version, token).ConfigureAwait(false);
        }
    }

    private async Task ShowSearchCompletionErrorAsync(string source, int version, CancellationToken token)
    {
        await Dispatcher.UIThread.InvokeAsync(() =>
        {
            if (IsLoaded && !token.IsCancellationRequested && version == _searchCompletionUpdateVersion
                && string.Equals(source, Query.Text ?? "", StringComparison.Ordinal))
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                    I18NManager.GetResource(SearchResources.Validation.SearchFailed.Title),
                    I18NManager.GetResource(SearchResources.Validation.CompletionFailed));
        });
    }

    private void SetSearchCompletionItems(IReadOnlyList<SearchCompletionItem> suggestions)
    {
        if (suggestions.Count is 0)
        {
            ClearSearchCompletionItems();
            return;
        }

        Suggestions.ItemsSource = suggestions;
    }

    private void ClearSearchCompletionItems()
    {
        _searchCompletionCancellationTokenSource?.Cancel();
        _searchCompletionCancellationTokenSource?.Dispose();
        _searchCompletionCancellationTokenSource = null;
        Suggestions.ItemsSource = null;
        Query.IsExpanded = false;
    }

    private void SearchHistoryButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: SearchHistoryEntry entry })
            return;

        if (DataContext is SearchPageViewModel viewModel)
            viewModel.SearchText = entry.Value;

        ExecuteSearch(entry.Value, false);
    }

    private void PinnedTagButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (sender is not Control { DataContext: string tag })
            return;

        if (DataContext is SearchPageViewModel viewModel)
            viewModel.SearchText = tag;

        ExecuteSearch(tag, false);
    }

    private void ExecuteSearch(string? searchText, bool advanced)
    {
        if (TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;
        if (DataContext is not SearchPageViewModel viewModel)
            return;

        if (string.IsNullOrWhiteSpace(searchText))
        {
            viewContainer.ShowWarning(
                I18NManager.GetResource(MainPageResources.SearchKeywordCannotBeBlank.Title),
                I18NManager.GetResource(MainPageResources.SearchKeywordCannotBeBlank.Content));
            return;
        }

        try
        {
            if (!advanced)
            {
                viewContainer.NavigateTo(new WorkSearchResultPage(searchText, viewModel.SelectedAdvancedOptionsType));
                return;
            }

            if (viewModel.SelectedAdvancedOptionsType is SimpleWorkType.Novel)
            {
                if (!viewModel.NovelForm.TryValidate(out var title, out var content))
                {
                    viewContainer.ShowWarning(title, content);
                    return;
                }

                var arguments = viewModel.NovelForm.BuildArguments(searchText);
                App.AppViewModel.HistoryPersistHelper.AddSearchHistory(searchText);
                viewContainer.NavigateTo(new WorkSearchResultPage(arguments));
            }
            else
            {
                if (!viewModel.IllustrationForm.TryValidate(out var title, out var content))
                {
                    viewContainer.ShowWarning(title, content);
                    return;
                }

                var arguments = viewModel.IllustrationForm.BuildArguments(searchText);
                App.AppViewModel.HistoryPersistHelper.AddSearchHistory(searchText);
                viewContainer.NavigateTo(new WorkSearchResultPage(arguments));
            }
        }
        catch (Exception ex)
        {
            viewContainer.ShowError(I18NManager.GetResource(SearchResources.Validation.SearchFailed.Title), ex.Message);
        }
    }

    private bool CommitSearchCompletion(SearchCompletionItem? completion)
    {
        if (completion is null)
            return false;

        ++_searchCompletionUpdateVersion;
        ClearSearchCompletionItems();
        _searchCompletionSource = null;

        switch (completion.Kind)
        {
            case SearchCompletionKind.OpenIllustration:
                return TryOpenIllustrationPage();

            case SearchCompletionKind.OpenNovel:
                return TryOpenNovelPage();

            case SearchCompletionKind.OpenUser:
                return TryOpenUserPage();

            case SearchCompletionKind.SearchUser:
                OpenUserSearchPage();
                return true;

            case SearchCompletionKind.Tag:
                CommitTagCompletion(completion.Text);
                return true;

            default:
                throw new ArgumentOutOfRangeException(nameof(completion));
        }
    }

    private bool TryOpenIllustrationPage()
    {
        if (!TryGetSearchId(out var id) || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return false;

        viewContainer.CreateIllustrationPage(id.ToString(), IPlatformInfo.Pixiv);
        return true;
    }

    private bool TryOpenNovelPage()
    {
        if (!TryGetSearchId(out var id) || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return false;

        viewContainer.CreateNovelPage(id);
        return true;
    }

    private bool TryOpenUserPage()
    {
        if (!TryGetSearchId(out var id) || TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return false;

        viewContainer.CreateUserPage(id);
        return true;
    }

    private void OpenUserSearchPage()
    {
        if (TopLevel.GetTopLevel(this)?.ViewContainer is not { } viewContainer)
            return;

        viewContainer.NavigateTo(new UserSearchResultPage(Query.Text?.Trim()));
    }

    private void CommitTagCompletion(string tag)
    {
        var text = Query.Text ?? "";
        Query.Text = ApplyKeywordCompletion(text, tag);
        Query.Focus();
        Query.CaretIndex = Query.Text?.Length ?? 0;
        Query.SelectionStart = Query.SelectionEnd = Query.CaretIndex;
    }

    private bool TryGetSearchId(out long id)
        => long.TryParse(Query.Text?.Trim(), out id);

    private static string GetLastKeyword(string text)
    {
        var lastSpaceIndex = text.LastIndexOf(' ');
        return lastSpaceIndex < 0 ? text : text[(lastSpaceIndex + 1)..];
    }

    private static string ApplyKeywordCompletion(string text, string keyword)
    {
        var lastSpaceIndex = text.LastIndexOf(' ');
        return lastSpaceIndex < 0
            ? keyword
            : string.Concat(text.AsSpan(0, lastSpaceIndex + 1), keyword);
    }
}
