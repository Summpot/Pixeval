using System;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using Pixeval.I18N;
using Pixeval.Utilities;
using Pixeval.ViewModels.Search;
using Pixeval.Views.Work;

namespace Pixeval.Views.Search;

public partial class SauceNaoSearchPage : ContentPage
{
    private object? _activePicker;

    public SauceNaoSearchPage()
    {
        InitializeComponent();
    }

    private void OnSearchKeyDown(object? sender, KeyEventArgs e)
    {
        if (!KeyboardShortcut.IsEditableTextInput(e.Source) && SauceNaoSearchPageViewModel.IsApiKeyExisted
            && DataContext is SauceNaoSearchPageViewModel viewModel)
            KeyboardShortcut.TryExecutePaste(e, viewModel.PasteCommand, this);
    }

    private async void OpenFileButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (_activePicker is not null || !SauceNaoSearchPageViewModel.IsApiKeyExisted
            || DataContext is not SauceNaoSearchPageViewModel viewModel
            || TopLevel.GetTopLevel(this) is not { StorageProvider: { } provider })
            return;
        var picker = _activePicker = new object();
        try
        {
            if (await provider.OpenFilePickerAsync(new FilePickerOpenOptions
            {
                AllowMultiple = false,
                FileTypeFilter = [FilePickerFileTypes.ImageAll, FilePickerFileTypes.All]
            }) is not [{ } file])
                return;
            using (file)
                if (ReferenceEquals(_activePicker, picker) && ReferenceEquals(DataContext, viewModel))
                    await viewModel.LoadFileAsync(file);
        }
        catch (Exception)
        {
            if (ReferenceEquals(_activePicker, picker) && ReferenceEquals(DataContext, viewModel))
                TopLevel.GetTopLevel(this)?.ViewContainer?.ShowError(
                    I18NManager.GetResource(MiscResources.ExceptionEncountered),
                    I18NManager.GetResource(SearchResources.SauceNAO.ImageLoadFailed));
        }
        finally
        {
            if (ReferenceEquals(_activePicker, picker))
                _activePicker = null;
        }
    }

    private void SearchButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (!SauceNaoSearchPageViewModel.IsApiKeyExisted
            || DataContext is not SauceNaoSearchPageViewModel { CanSearch: true } viewModel
            || TopLevel.GetTopLevel(this) is not { ViewContainer: { } viewContainer })
            return;
        viewContainer.NavigateTo(new ArtworkSauceNaoSearchResultPage(SauceNaoSearchPageViewModel.ApiKey, viewModel.File));
    }

    #region Disposal

    /// <inheritdoc />
    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);

        if (DataContext is SauceNaoSearchPageViewModel vm)
            vm.RefreshApiKeyState();
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _activePicker = null;
        (DataContext as SauceNaoSearchPageViewModel)?.CancelLoad();
        base.OnUnloaded(e);
    }

    #endregion
}
