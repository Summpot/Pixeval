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
using Avalonia.Controls.Primitives;
using Avalonia.Interactivity;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.Config;
using Pixeval.Utilities;
using Pixeval.Views.Login;
using Pixeval.Views.Viewers;

namespace Pixeval.Views.Shell;

public partial class TabViewContainer : ViewContainerBase
{
    private const double RailBreakpoint = 720;

    internal bool EnableTabTearOff { get; set; }

    public static readonly DirectProperty<TabViewContainer, Page?> SelectedPageProperty =
        AvaloniaProperty.RegisterDirect<TabViewContainer, Page?>(nameof(SelectedPage), container => container.SelectedPage);

    private readonly List<Page> _recentPages = [];
    private readonly List<(Control Control, NavigationMenuItem Item)> _destinations = [];
    private NavigationPageDefinition? _newTabPage;
    private TopLevel? _host;
    private IDisposable? _localization;
    private bool _activated;
    private readonly IUiHost _uiHost;
    private readonly IAppUpdateNotificationCoordinator _updates;
    private readonly IServiceProvider _services;
    private readonly IUserSessionService _session;
    public IUserSessionService Session => _session;
    private readonly NavigationMenuDocument _document;
    private readonly INavigationService _navigation;

    protected override Panel DialogPanel => DialogDeclarations;

    public Page? SelectedPage
    {
        get;
        private set => SetAndRaise(SelectedPageProperty, ref field, value);
    }

    public TabViewContainer(
        IAppUpdateNotificationCoordinator updateCoordinator,
        IUiHost uiHost,
        INavigationService navigation,
        IServiceProvider services)
    {
        _services = services;
        _uiHost = uiHost;
        _updates = updateCoordinator;
        _session = services.GetRequiredService<IUserSessionService>();
        _document = services.GetRequiredService<NavigationMenuDocument>();
        _navigation = navigation;
        UiServices.SetProvider(this, services);
        Pixeval.Controls.Source.SetImageProvider(this, services.GetService<IImageProviderService>());
        DataContext = ActivatorUtilities.CreateInstance<TabViewContainerViewModel>(services);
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
        _uiHost.Attach(this, _host);
        _host.BackRequested += OnBackRequested;
        if (_host is Window window)
        {
            window.Closed -= OnWindowClosed;
            window.Closed += OnWindowClosed;
        }
        _session.PropertyChanged += OnSettingsChanged;
        _document.Changed += ReloadNavigation;
        _localization = AppLocalization.Instance.Subscribe(ReloadNavigation);
        ReloadNavigation();
        if (!_activated)
        {
            _activated = true;
            await _updates.CheckAndNotifyUpdatesAsync();
        }
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _session.PropertyChanged -= OnSettingsChanged;
        _document.Changed -= ReloadNavigation;
        _localization?.Dispose();
        _localization = null;
        if (_host is not null)
            _host.BackRequested -= OnBackRequested;
        _uiHost.Detach(this);
        _host = null;
        base.OnUnloaded(e);
    }

    private void OnWindowClosed(object? sender, EventArgs e)
    {
        if (sender is Window window)
            window.Closed -= OnWindowClosed;
        CloseNotifications();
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
        AddMenuAction(Strings.MainPageCloseTab(), pages.Length > 1, () => RemovePage(page, dispose: true));
        foreach (var (scope, label) in new[]
        {
            (TabCloseScope.Others, Strings.MainPageTabContextMenuCloseOtherTabs()),
            (TabCloseScope.Left, Strings.MainPageTabContextMenuCloseTabsToLeft()),
            (TabCloseScope.Right, Strings.MainPageTabContextMenuCloseTabsToRight())
        })
        {
            var targets = TabClosePlanner.GetTargets(pages, page, scope);
            AddMenuAction(label, targets.Count > 0, () =>
            {
                SelectPage(page);
                foreach (var target in targets)
                    RemovePage(target, dispose: true);
            });
        }
        if (EnableTabTearOff && _host is Window source)
            AddMenuAction(Strings.MainPageMoveTabToWindow(), pages.Length > 1, () =>
            {
                var container = ActivatorUtilities.CreateInstance<TabViewContainer>(_services);
                container.EnableTabTearOff = true;
                var window = new Window().Fork(source);
                window.Content = container;
                RemovePage(page, dispose: false);
                container.NavigateTo(page);
                window.Show();
            });
        return menu;

        void AddMenuAction(string label, bool enabled, Action action)
        {
            var item = new MenuItem { Header = label, IsEnabled = enabled };
            item.Click += (_, _) => action();
            menu.Items.Add(item);
        }
    }

    public void ReloadNavigation()
    {
        var navigation = NavigationYamlParser.ParseOrDefault(_document.Text);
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

    public bool TrySelectPage(Type type)
    {
        if (_recentPages.LastOrDefault(page => page.GetType() == type) is not { } page)
            return false;
        SelectPage(page);
        return true;
    }

    private void OpenDestination(NavigationPageItem item)
    {
        if (item.NeedLogin && !_session.IsLoggedIn)
            return;
        if (_recentPages.LastOrDefault(page => NavigationPageRegistry.IsDestination(page, item.PageType)) is { } existing)
            SelectPage(existing);
        else if (NavigationPageRegistry.TryGetPage(item.PageKey, out var definition))
            NavigateTo(NavigationPageRegistry.MarkDestination(_navigation.CreatePage(definition.PageType)));
    }

    private void UpdateNavigationState()
    {
        var loggedIn = _session.IsLoggedIn;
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
        if (e.PropertyName is not nameof(IUserSessionService.IsLoggedIn))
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
        if (_newTabPage is { } target && (!target.NeedLogin || _session.IsLoggedIn))
            NavigateTo(NavigationPageRegistry.MarkDestination(_navigation.CreatePage(target.PageType)));
    }

    private void CloseCurrentTab(object? sender, RoutedEventArgs e)
    {
        if (SelectedPage is { } page && _recentPages.Count > 1)
            RemovePage(page, dispose: true);
    }

    private void OpenMyPage_OnClick(object? sender, RoutedEventArgs e) => _navigation.NavigateToUser(_session.CurrentUserId, this);

    private void SwitchAccount_OnClicked(object? sender, RoutedEventArgs e) =>
        _navigation.NavigateToLogin(sourceControl: this);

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
