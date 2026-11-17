// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Diagnostics.CodeAnalysis;
using System.Threading.Tasks;
using AutoSettingsPage.Models;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using CommunityToolkit.Avalonia.Controls;
using CommunityToolkit.Mvvm.Input;
using Pixeval.ViewModels.Settings;

namespace Pixeval.Views.Settings;

/// <summary>
/// Settings landing page. Business interactions live in <see cref="SettingsPageViewModel"/>;
/// this view manages visual/layout state, keyboard card activation, and view-lifetime synchronization.
/// </summary>
public partial class SettingsMainView : ContentPage
{
    private bool _isNavigating;
    private SettingsPageViewModel? _attachedViewModel;

    internal Func<Task>? PurgeCacheAsyncHook
    {
        get;
        set
        {
            field = value;
            if (DataContext is SettingsPageViewModel vm)
                vm.PurgeCacheAsyncHook = value;
        }
    }

    public SettingsMainView()
    {
        InitializeComponent();
        AddHandler(KeyDownEvent, OnSettingsCardKeyDown);
    }

    /// <inheritdoc />
    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _isNavigating = false;
        AttachViewModel(DataContext as SettingsPageViewModel);
    }

    /// <inheritdoc />
    protected override void OnUnloaded(RoutedEventArgs e)
    {
        DetachViewModel();
        _isNavigating = false;
        base.OnUnloaded(e);
    }

    /// <inheritdoc />
    protected override void OnDataContextChanged(EventArgs e)
    {
        base.OnDataContextChanged(e);
        if (!IsLoaded)
            return;
        if (!ReferenceEquals(_attachedViewModel, DataContext))
        {
            DetachViewModel();
            AttachViewModel(DataContext as SettingsPageViewModel);
        }
    }

    /// <inheritdoc />
    protected override void OnSizeChanged(SizeChangedEventArgs e)
    {
        base.OnSizeChanged(e);
        Classes.Set("narrow", e.NewSize.Width <= 480);
    }

    private void AttachViewModel(SettingsPageViewModel? vm)
    {
        _attachedViewModel = vm;
        if (vm is null)
            return;
        vm.PurgeCacheAsyncHook = PurgeCacheAsyncHook;
        vm.AttachViewLifetime(RestoreResetCardFocus);
    }

    private void DetachViewModel()
    {
        var vm = _attachedViewModel;
        _attachedViewModel = null;
        vm?.DetachViewLifetime();
    }

    private void RestoreResetCardFocus()
    {
        if (IsLoaded && ResetDefaultSettingsCard is { IsEffectivelyVisible: true, IsEffectivelyEnabled: true, Focusable: true })
            _ = ResetDefaultSettingsCard.Focus();
    }

    private void OnSettingsCardKeyDown(object? sender, KeyEventArgs e)
    {
        if (!e.Handled
            && e.KeyModifiers is KeyModifiers.None
            && e.Key is Key.Enter or Key.Space
            && e.Source is SettingsCard { IsClickEnabled: true, IsEffectivelyEnabled: true } card)
        {
            e.Handled = true;
            card.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, card));
        }
    }

    private async Task PushAsync<[DynamicallyAccessedMembers(DynamicallyAccessedMemberTypes.PublicConstructors)] TPage>(object? parameter = null) where TPage : Page
    {
        if (_isNavigating || !IsLoaded || this.AppNavigation is not { } navigation)
            return;

        _isNavigating = true;
        try
        {
            await navigation.PushAsync<TPage>(this, parameter);
        }
        finally
        {
            if (IsLoaded)
                _isNavigating = false;
        }
    }

    [RelayCommand]
    private Task OpenGroupAsync(ISettingsGroup? group) =>
        group is null ? Task.CompletedTask : PushAsync<SettingsSubView>(group);

    [RelayCommand]
    private Task OpenAboutAsync() => PushAsync<AboutPage>();

    [RelayCommand]
    private Task OpenHelpAsync() => PushAsync<HelpPage>();

    [RelayCommand]
    private Task OpenNavigationSettingsAsync() => PushAsync<NavigationSettingsPage>();
}
