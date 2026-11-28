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
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using RailTokens = Material3Expressive.Tokens.MaterialTokens.Comp.WideNavigationRail;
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

    static TabViewContainer()
    {
        NavigationPage.CanGoBackProperty.Changed.AddClassHandler<NavigationPage>((frame, _) =>
            frame.FindAncestorOfType<TabViewContainer>()?.RefreshBackButton());
        IsVisibleProperty.Changed.AddClassHandler<NavigationPage>((frame, _) =>
            frame.FindAncestorOfType<TabViewContainer>()?.RefreshBackButton());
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
        Rail.State.PropertyChanged += (_, change) =>
        {
            if (change.Property == WideNavigationRailState.TargetValueProperty)
                UpdateRailHeights();
        };
        SizeChanged += (_, args) => UpdateLayoutMode(args.NewSize);
        UpdateLayoutMode(Bounds.Size);
        AddHandler(ViewModelDisposal.ViewModelDisposalEvent, OnViewModelDisposal, handledEventsToo: true);
        AddHandler(ViewModelDisposal.RequestDisposeEvent, OnRequestDispose, handledEventsToo: true);
    }

    private void UpdateLayoutMode(Size size)
    {
        FooterScroller.MaxHeight = size.Height / 2;
        RailPane.IsVisible = size.Width >= RailBreakpoint;
        BottomNavigation.IsVisible = Drawer.GesturesEnabled = !RailPane.IsVisible;
        if (RailPane.IsVisible && Drawer.State.TargetValue is DrawerValue.Open)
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
        {
            DisposePage(page);
            ((TabPagePresenter) page.Parent!).Child = null;
        }
        SelectedPage = null;
        PageHost.Children.Clear();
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
            var title = new TextBlock { MaxWidth = 180, TextTrimming = Avalonia.Media.TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center };
            title[!TextBlock.TextProperty] = page.GetObservable(Page.HeaderProperty).ToBinding();
            var close = new IconButton { Symbol = MaterialSymbols.MaterialSymbolCodepoint.Close, Width = 32, Height = 32 };
            AutomationProperties.SetName(close, Strings.MainPageCloseTab());
            close.Click += (_, args) => { args.Handled = true; CloseTab(page); };
            tab.Content = new StackPanel { Orientation = Orientation.Horizontal, Children = { title, close } };
            tab.AddHandler(PointerPressedEvent, (_, args) =>
            {
                if (args.GetCurrentPoint(tab).Properties.PointerUpdateKind == PointerUpdateKind.MiddleButtonPressed)
                {
                    args.Handled = true;
                    CloseTab(page);
                }
            }, RoutingStrategies.Tunnel);
            tab[!Tab.IconProperty] = page.GetObservable(Page.IconProperty).ToBinding();
            tab.Click += (_, _) => SelectPage(page);
            tab.ContextRequested += (_, args) =>
            {
                tab.ContextMenu = CreateTabMenu(page);
                tab.ContextMenu.Open(tab);
                args.Handled = true;
            };
            Tabs.Items.Add(tab);
            SelectPage(page);

            // Keep the page attached and leave its own visibility under page control.
            var host = new TabPagePresenter();
            host[!IsVisibleProperty] = tab.GetObservable(Tab.IsSelectedProperty).ToBinding();
            PageHost.Children.Add(host);
            host.Child = page;
        }
        else
        {
            SelectPage(page);
        }
        if (removeCurrentPage && previous is not null && !ReferenceEquals(previous, page))
            RemovePage(previous, dispose: true);
    }

    private void SelectPage(Page page)
    {
        if (ReferenceEquals(SelectedPage, page))
            return;
        _ = _recentPages.Remove(page);
        _recentPages.Add(page);
        SelectedPage = page;
        UpdateSelection();
    }

    private void RemovePage(Page page, bool dispose)
    {
        if (!_recentPages.Remove(page))
            return;
        var tab = Tabs.Items.OfType<Tab>().First(item => ReferenceEquals(item.Tag, page));
        tab.ClearValue(Tab.IconProperty);
        _ = Tabs.Items.Remove(tab);
        if (dispose)
            DisposePage(page);
        var host = (TabPagePresenter) page.Parent!;
        host.Child = null;
        PageHost.Children.Remove(host);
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
        Tabs.IsVisible = Tabs.Items.Count > 0;
        Dispatcher.UIThread.Post(RefreshBackButton, DispatcherPriority.Loaded);
        UpdateNavigationState();
    }

    private ContextMenu CreateTabMenu(Page page)
    {
        var pages = Tabs.Items.OfType<Tab>().Select(tab => (Page) tab.Tag!).ToArray();
        var menu = new ContextMenu();
        AddMenuAction(Strings.MainPageCloseTab(), true, () => CloseTab(page));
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
        FooterRail.Items.Clear();
        BottomNavigation.Items.Clear();
        DrawerItems.Children.Clear();
        _destinations.Clear();
        foreach (var item in navigation.HeaderItems)
        {
            AddRailItem(Rail, item);
            AddDrawerItem(item, 0);
        }
        if (navigation.FooterItems.Count > 0)
            DrawerItems.Children.Add(new Separator());
        foreach (var item in navigation.FooterItems)
        {
            AddRailItem(FooterRail, item);
            AddDrawerItem(item, 0);
        }
        foreach (var item in navigation.HeaderItems.Take(4))
        {
            var button = new NavigationBarItem { Icon = Icon(item), Label = item.Header };
            ConfigureDestination(button, item);
            BottomNavigation.Items.Add(button);
        }
        UpdateRailHeights();
        UpdateNavigationState();
    }

    // The rail fills its measure constraint. Give each scrollable group a finite content height.
    private void UpdateRailHeights()
    {
        var expanded = Rail.State.TargetValue == WideNavigationRailValue.Expanded;
        var heightKey = expanded ? RailTokens.ExpandedItemMinHeight : RailTokens.CollapsedItemMinHeight;
        var gapKey = expanded ? RailTokens.ExpandedItemVerticalSpace : RailTokens.CollapsedItemVerticalSpace;
        if (!this.TryFindResource(heightKey, ActualThemeVariant, out var height) || height is not double row ||
            !this.TryFindResource(gapKey, ActualThemeVariant, out var spacing) || spacing is not double gap)
            return;
        SizeGroup(Rail);
        SizeGroup(FooterRail);

        void SizeGroup(WideNavigationRail group)
        {
            var count = group.ItemCount;
            group.Height = count == 0 ? 0 : group.ContentPadding.Top + group.ContentPadding.Bottom +
                count * row + (count - 1) * gap;
        }
    }

    private void AddRailItem(WideNavigationRail rail, NavigationMenuItem item)
    {
        var button = new WideNavigationRailItem { Icon = Icon(item), Label = item.Header };
        ConfigureDestination(button, item);
        rail.Items.Add(button);
    }

    private void ConfigureDestination(Button button, NavigationMenuItem item)
    {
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
        _destinations.Add((button, item));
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

        DrawerItems.Children.Add(new Separator());
        DrawerItems.Children.Add(new TextBlock { Classes = { "drawerGroup" }, Text = item.Header, Margin = new Thickness(16 + depth * 12, 16, 16, 4) });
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
            if (control is WideNavigationRailItem rail)
                rail.IsSelected = ContainsPage(item);
            else if (control is NavigationBarItem bar)
                bar.IsSelected = ContainsPage(item);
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
        try
        {
            if (RailPane.IsVisible)
                await Rail.State.ToggleAsync();
            else
                await Drawer.State.OpenAsync();
        }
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

    private void RefreshBackButton() =>
        BackButton.IsVisible = SelectedPage is { } page && page.GetVisualDescendants().Prepend(page)
            .OfType<NavigationPage>().Any(frame => frame.IsEffectivelyVisible && frame.CanGoBack);

    private void CloseTab(Page page)
    {
        if (_recentPages.Count == 1 && _host is Window window)
            window.Close();
        else
            RemovePage(page, dispose: true);
    }

    private void MinimizeWindow(object? sender, RoutedEventArgs e)
    {
        if (_host is Window { CanMinimize: true } window)
            window.WindowState = WindowState.Minimized;
    }

    private void ToggleMaximizeWindow(object? sender, RoutedEventArgs e)
    {
        if (_host is Window { WindowState: WindowState.Maximized, CanResize: true } maximized)
            maximized.WindowState = WindowState.Normal;
        else if (_host is Window { WindowState: WindowState.Normal, CanMaximize: true } normal)
            normal.WindowState = WindowState.Maximized;
    }

    private void CloseWindow(object? sender, RoutedEventArgs e) => (_host as Window)?.Close();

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
