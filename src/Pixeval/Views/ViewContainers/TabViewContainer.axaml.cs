// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Linq;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Primitives;
using Avalonia.Interactivity;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.AppManagement;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Utilities;
using Pixeval.Views.Login;
using Pixeval.Views.Viewers;

namespace Pixeval.Views.ViewContainers;

public partial class TabViewContainer : ViewContainerBase
{
    private const double RailBreakpoint = 720;

    public static readonly DirectProperty<TabViewContainer, Page?> SelectedPageProperty =
        AvaloniaProperty.RegisterDirect<TabViewContainer, Page?>(nameof(SelectedPage), container => container.SelectedPage);

    private readonly List<Page> _recentPages = [];
    private readonly List<(Control Control, NavigationMenuItem Item)> _destinations = [];
    private NavigationPageDefinition? _newTabPage;
    private TopLevel? _host;
    private TopLevel? _registeredHost;
    private bool _activated;

    protected override Panel DialogPanel => DialogDeclarations;

    public Page? SelectedPage
    {
        get;
        private set => SetAndRaise(SelectedPageProperty, ref field, value);
    }

    public TabViewContainer()
    {
        InitializeComponent();
        SizeChanged += (_, args) => UpdateLayoutMode(args.NewSize.Width);
        UpdateLayoutMode(Bounds.Width);
        AddHandler(ViewModelDisposal.ViewModelDisposalEvent, OnViewModelDisposal, handledEventsToo: true);
        AddHandler(ViewModelDisposal.RequestDisposeEvent, OnRequestDispose, handledEventsToo: true);
    }

    private void UpdateLayoutMode(double width)
    {
        RailScroller.IsVisible = width >= RailBreakpoint;
        MenuButton.IsVisible = Drawer.GesturesEnabled = !RailScroller.IsVisible;
        if (RailScroller.IsVisible && Drawer.State.TargetValue is DrawerValue.Open)
            _ = CloseDrawerAsync();
    }

    protected override async void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _host = TopLevel.GetTopLevel(this);
        if (_host is null)
            return;
        _host.BackRequested += OnBackRequested;
        if (_host is Window window)
        {
            window.Closed -= OnWindowClosed;
            window.Closed += OnWindowClosed;
        }
        PixevalSettings.Instance.PropertyChanged += OnSettingsChanged;
        App.AppViewModel.NavigationMenuChanged += ReloadNavigation;
        ReloadNavigation();
        if (!ReferenceEquals(_registeredHost, _host))
        {
            _registeredHost = _host;
            Manager = new WindowNotificationManager(_host) { MaxItems = 3, Position = NotificationPosition.BottomRight };
            FlushPendingNotifications();
        }
        if (!_activated)
        {
            _activated = true;
            await App.AppViewModel.AppServiceProvider.GetRequiredService<IWindowActivationService>().ActivateAsync(this);
        }
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        PixevalSettings.Instance.PropertyChanged -= OnSettingsChanged;
        App.AppViewModel.NavigationMenuChanged -= ReloadNavigation;
        if (_host is not null)
            _host.BackRequested -= OnBackRequested;
        _host = null;
        base.OnUnloaded(e);
    }

    private void OnWindowClosed(object? sender, EventArgs e)
    {
        if (sender is Window window)
            window.Closed -= OnWindowClosed;
        foreach (var page in _recentPages.ToArray())
            DisposePage(page);
        SelectedPage = null;
        Tabs.Items.Clear();
        _recentPages.Clear();
        (DataContext as IDisposable)?.Dispose();
    }

    private async void OnBackRequested(object? sender, RoutedEventArgs e)
    {
        if (e.Handled || DialogPanel.Children.Count > 0 || Drawer.State.TargetValue is DrawerValue.Open || SelectedPage is not { } page)
            return;
        var frame = page.GetVisualDescendants().Prepend(page).OfType<NavigationPage>()
            .LastOrDefault(candidate => candidate.IsEffectivelyVisible
                && (candidate.IsNavigating || candidate.ModalStack.Count > 0 || candidate.CanGoBack));
        if (frame is not null)
        {
            e.Handled = true;
            if (frame.IsNavigating)
                return;
            if (frame.ModalStack.Count > 0)
                await frame.PopModalAsync();
            else
                await frame.PopAsync();
        }
        else if (_recentPages.Count > 1)
        {
            e.Handled = true;
            RemovePage(page, dispose: true);
        }
    }

    public override void NavigateTo(Page page, bool removeCurrentPage = false)
    {
        var previous = SelectedPage;
        if (!_recentPages.Contains(page))
        {
            var tab = new Tab { Tag = page, ContentLayout = TabContentLayout.Leading };
            tab[!ContentControl.ContentProperty] = page.GetObservable(Page.HeaderProperty).ToBinding();
            tab[!Tab.IconProperty] = page.GetObservable(Page.IconProperty).ToBinding();
            tab.Click += (_, _) => SelectPage(page);
            tab.ContextRequested += (_, args) =>
            {
                tab.ContextMenu = CreateTabMenu(page);
                tab.ContextMenu.Open(tab);
                args.Handled = true;
            };
            Tabs.Items.Add(tab);
        }
        SelectPage(page);
        if (removeCurrentPage && previous is not null && !ReferenceEquals(previous, page))
            RemovePage(previous, dispose: true);
    }

    private void SelectPage(Page page)
    {
        _ = _recentPages.Remove(page);
        _recentPages.Add(page);
        SelectedPage = page;
        UpdateSelection();
    }

    private void RemovePage(Page page, bool dispose)
    {
        if (!_recentPages.Remove(page))
            return;
        if (dispose)
            DisposePage(page);
        var tab = Tabs.Items.OfType<Tab>().First(item => ReferenceEquals(item.Tag, page));
        tab.ClearValue(Tab.IconProperty);
        _ = Tabs.Items.Remove(tab);
        if (ReferenceEquals(SelectedPage, page))
            SelectedPage = _recentPages.LastOrDefault();
        UpdateSelection();
    }

    private static void DisposePage(Page page)
    {
        var request = new RoutedEventArgs(ViewModelDisposal.RequestDisposeEvent, page);
        page.RaiseEvent(request);
        if (!request.Handled)
            ViewModelDisposal.Dispose(page);
    }

    private void UpdateSelection()
    {
        var index = -1;
        for (var i = 0; i < Tabs.Items.Count; i++)
        {
            var tab = (Tab) Tabs.Items[i]!;
            tab.IsSelected = ReferenceEquals(tab.Tag, SelectedPage);
            if (tab.IsSelected)
                index = i;
        }
        Tabs.SelectedIndex = index;
        Tabs.IsVisible = CloseTabButton.IsVisible = Tabs.Items.Count > 1;
        UpdateNavigationState();
    }

    private ContextMenu CreateTabMenu(Page page)
    {
        var pages = Tabs.Items.OfType<Tab>().Select(tab => (Page) tab.Tag!).ToArray();
        var menu = new ContextMenu();
        AddMenuAction(MainPageResources.CloseTab, pages.Length > 1, () => RemovePage(page, dispose: true));
        foreach (var (scope, key) in new[]
        {
            (TabCloseScope.Others, MainPageResources.TabContextMenu.CloseOtherTabs),
            (TabCloseScope.Left, MainPageResources.TabContextMenu.CloseTabsToLeft),
            (TabCloseScope.Right, MainPageResources.TabContextMenu.CloseTabsToRight)
        })
        {
            var targets = TabClosePlanner.GetTargets(pages, page, scope);
            AddMenuAction(key, targets.Count > 0, () =>
            {
                SelectPage(page);
                foreach (var target in targets)
                    RemovePage(target, dispose: true);
            });
        }
        if (_host is Window source)
            AddMenuAction(MainPageResources.MoveTabToWindow, pages.Length > 1, () =>
            {
                var container = new TabViewContainer();
                var window = new Window().Fork(source);
                window.Content = container;
                RemovePage(page, dispose: false);
                container.NavigateTo(page);
                window.Show();
            });
        return menu;

        void AddMenuAction(string key, bool enabled, Action action)
        {
            var item = new MenuItem { Header = I18NManager.GetResource(key), IsEnabled = enabled };
            item.Click += (_, _) => action();
            menu.Items.Add(item);
        }
    }

    private void ReloadNavigation()
    {
        var navigation = NavigationYamlParser.ParseOrDefault(App.AppViewModel.NavigationMenuYamlText);
        _newTabPage = navigation.NewTabPage;
        Rail.Items.Clear();
        DrawerItems.Children.Clear();
        _destinations.Clear();
        foreach (var item in navigation.HeaderItems.Concat(navigation.FooterItems))
        {
            var button = new NavigationRailItem { Icon = Icon(item), Label = item.Header, Width = 88 };
            AutomationProperties.SetName(button, item.Header);
            ToolTip.SetTip(button, item.Header);
            if (item is NavigationPageItem page)
                button.Click += (_, _) => OpenDestination(page);
            else
            {
                var flyout = new MenuFlyout();
                foreach (var child in item.Children)
                    flyout.Items.Add(CreateMenuItem(child));
                button.Flyout = flyout;
            }
            Rail.Items.Add(button);
            _destinations.Add((button, item));
            AddDrawerItem(item, 0);
        }
        UpdateNavigationState();
    }

    private MenuItem CreateMenuItem(NavigationMenuItem item)
    {
        var menu = new MenuItem { Header = item.Header, Icon = Icon(item) };
        if (item is NavigationPageItem page)
            menu.Click += (_, _) => OpenDestination(page);
        foreach (var child in item.Children)
            menu.Items.Add(CreateMenuItem(child));
        _destinations.Add((menu, item));
        return menu;
    }

    private void AddDrawerItem(NavigationMenuItem item, int depth)
    {
        if (item is NavigationPageItem page)
        {
            var button = new NavigationDrawerItem { Content = item.Header, Icon = Icon(item), Margin = new Thickness(depth * 12, 0, 0, 0) };
            button.Click += async (_, _) =>
            {
                OpenDestination(page);
                await CloseDrawerAsync();
            };
            DrawerItems.Children.Add(button);
            _destinations.Add((button, item));
            return;
        }

        DrawerItems.Children.Add(new TextBlock { Text = item.Header, Margin = new Thickness(16 + depth * 12, 16, 16, 4) });
        foreach (var child in item.Children)
            AddDrawerItem(child, depth + 1);
    }

    private static MaterialSymbol Icon(NavigationMenuItem item) => new() { Symbol = item.Icon };

    private void OpenDestination(NavigationPageItem item)
    {
        if (item.NeedLogin && !PixevalSettings.Instance.IsLoggedIn)
            return;
        if (_recentPages.LastOrDefault(page => NavigationPageRegistry.IsDestination(page, item.PageType)) is { } existing)
            SelectPage(existing);
        else if (NavigationPageRegistry.TryGetPage(item.PageKey, out var definition))
            NavigateTo(definition.CreatePage());
    }

    private void UpdateNavigationState()
    {
        var loggedIn = PixevalSettings.Instance.IsLoggedIn;
        NewTabButton.IsVisible = _newTabPage is { } target && (!target.NeedLogin || loggedIn);
        foreach (var (control, item) in _destinations)
        {
            control.IsEnabled = !item.NeedLogin || loggedIn;
            if (control is NavigationRailItem rail)
                rail.IsSelected = ContainsPage(item);
            else if (control is NavigationDrawerItem drawer)
                drawer.IsSelected = ContainsPage(item);
        }
    }

    private bool ContainsPage(NavigationMenuItem item) => item is NavigationPageItem page
        ? NavigationPageRegistry.IsDestination(SelectedPage, page.PageType)
        : item.Children.Any(ContainsPage);

    private void OnSettingsChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is not nameof(PixevalSettings.IsLoggedIn))
            return;
        if (Dispatcher.UIThread.CheckAccess())
            UpdateNavigationState();
        else
            Dispatcher.UIThread.Post(UpdateNavigationState);
    }

    private async void OpenDrawer(object? sender, RoutedEventArgs e)
    {
        try { await Drawer.State.OpenAsync(); }
        catch (OperationCanceledException) { }
    }

    private async Task CloseDrawerAsync()
    {
        try { await Drawer.State.CloseAsync(); }
        catch (OperationCanceledException) { }
    }

    private void OpenNewTab(object? sender, RoutedEventArgs e)
    {
        if (_newTabPage is { } target && (!target.NeedLogin || PixevalSettings.Instance.IsLoggedIn))
            NavigateTo(target.CreatePage());
    }

    private void CloseCurrentTab(object? sender, RoutedEventArgs e)
    {
        if (SelectedPage is { } page && _recentPages.Count > 1)
            RemovePage(page, dispose: true);
    }

    private void OpenMyPage_OnClick(object? sender, RoutedEventArgs e) => this.CreateUserPage(PixevalSettings.MyId);

    private void SwitchAccount_OnClicked(object? sender, RoutedEventArgs e) =>
        NavigateTo(NavigationPageRegistry.CreateDestination<LoginPage>());

    private void OnViewModelDisposal(object? sender, ViewModelDisposalEventArgs e)
    {
        if (e.Source is not Control source)
            return;
        var page = source as Page;
        if (page is null || !_recentPages.Contains(page))
            page = source.GetLogicalAncestors().OfType<Page>().FirstOrDefault(_recentPages.Contains);
        if (page is null)
            return;
        ViewModelDisposal.Register(page, e.Disposable);
        e.Handled = true;
    }

    private static void OnRequestDispose(object? sender, RoutedEventArgs e)
    {
        if (e.Source is Control control)
        {
            ViewModelDisposal.Dispose(control);
            e.Handled = true;
        }
    }
}
