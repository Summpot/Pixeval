// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Input;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using Avalonia.VisualTree;
using CommunityToolkit.Mvvm.Input;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.AppManagement;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Utilities;
using Pixeval.Views.Login;
using Pixeval.Views.Settings;
using Pixeval.Views.Viewers;
using TabView.Avalonia;

namespace Pixeval.Views.ViewContainers;

public sealed partial class TabViewContainer : ViewContainerBase
{
    public static readonly DirectProperty<TabViewContainer, bool> CanCreateNewTabProperty =
        AvaloniaProperty.RegisterDirect<TabViewContainer, bool>(
            nameof(CanCreateNewTab),
            static container => container.CanCreateNewTab);

    private static readonly object _ClosedSentinel = new();
    private readonly ConditionalWeakTable<Control, object> _closedPages = new();
    private NavigationConfiguration _navigationConfiguration = null!;
    private readonly IWindowActivationService _activationService;
    private CancellationTokenSource? _loggingInHintCancellationTokenSource;
    private bool _syncingSelection;

    public ObservableCollection<NavigationMenuItem> HeaderNavigationItems { get; } = [];

    public ObservableCollection<NavigationMenuItem> FooterNavigationItems { get; } = [];

    public static ICommand OpenNavigationItemCommand { get; } = new RelayCommand<Control>(OpenNavigationItem);

    public bool CanCreateNewTab
    {
        get;
        private set => SetAndRaise(CanCreateNewTabProperty, ref field, value);
    }

    static TabViewContainer()
    {
        RegisterNavigationItemInputHandlers<Button>();
        RegisterNavigationItemInputHandlers<MenuItem>();
        ContextRequestedEvent.AddClassHandler<TabsViewItem>(
            TabsViewItem_OnContextRequested,
            RoutingStrategies.Bubble,
            handledEventsToo: true);
    }

    public TabViewContainer()
    {
        _activationService = App.AppViewModel.AppServiceProvider.GetRequiredService<IWindowActivationService>();
        InitializeComponent();

        RebuildNavigation();

        AddHandler(
            ViewModelDisposal.ViewModelDisposalEvent,
            OnViewModelDisposal,
            RoutingStrategies.Bubble,
            handledEventsToo: true);

        AddHandler(
            ViewModelDisposal.RequestDisposeEvent,
            OnRequestDispose,
            RoutingStrategies.Bubble,
            handledEventsToo: true);

        TabsControl.AddHandler(
            SelectingItemsControl.SelectionChangedEvent,
            OnTabsControlSelectionChangedBubble,
            RoutingStrategies.Bubble);

        _loggingInHintCancellationTokenSource = new();
        _ = ShowLoggingInHintAsync(_loggingInHintCancellationTokenSource.Token);
    }

    private async Task ShowLoggingInHintAsync(CancellationToken token)
    {
        try
        {
            await Task.Delay(5000, token);
            if (token.IsCancellationRequested)
                return;

            if (Dispatcher.UIThread.CheckAccess())
                LoggingInDescriptionTextBlock.IsVisible = true;
            else
                await Dispatcher.UIThread.InvokeAsync(() =>
                {
                    if (!token.IsCancellationRequested)
                        LoggingInDescriptionTextBlock.IsVisible = true;
                });
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
    }

    public void SetInterTabController(bool set)
    {
        TabsControl.InterTabController = set ? new InterTabController { InterTabClient = new PixevalInterTabClient() } : null;
    }

    /// <inheritdoc />
    protected override async void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        if (TopLevel.GetTopLevel(this) is Window window)
        {
            window.Closed -= OnWindowClosed;
            window.Closed += OnWindowClosed;
        }
        Manager = new WindowNotificationManager(TopLevel.GetTopLevel(this))
        {
            MaxItems = 3,
            Position = NotificationPosition.BottomRight
        };
        FlushPendingNotifications();
        RegisterContentDialogHost(TopLevel.GetTopLevel(this));

        await _activationService.ActivateAsync(this);
    }

    /// <summary>Raised after a page has been added, selected and any replaced page closed.</summary>
    public event EventHandler<Page>? PageOpened;

    /// <inheritdoc />
    public override void NavigateTo(
        Page page,
        bool removeCurrentPage = false)
    {
        if (TabsControl.Pages is not IList<Page> pages)
            throw new InvalidOperationException($"{nameof(TabsControl)} must use a mutable {nameof(TabsControl.Pages)} collection.");

        pages.Add(page);

        var selected = TabsControl.SelectedPage;
        TabsControl.SelectedIndex = pages.Count - 1;

        if (removeCurrentPage)
            if (selected is not null)
            {
                ClosePage(selected);
            }
        PageOpened?.Invoke(this, page);
    }

    private void OnWindowClosed(object? sender, EventArgs args)
    {
        if (sender is Window window)
            window.Closed -= OnWindowClosed;
        _loggingInHintCancellationTokenSource?.Cancel();
        _loggingInHintCancellationTokenSource?.Dispose();
        _loggingInHintCancellationTokenSource = null;
        CloseAllPages();
        if (DataContext is IDisposable disposable)
            disposable.Dispose();
        DataContext = null;
    }

    public IReadOnlyList<Page> Pages => TabsControl.Pages?.ToArray() ?? [];

    public Page? SelectedPage => TabsControl.SelectedPage;

    public void SelectPage(Page page)
    {
        if (TabsControl.Pages is IList<Page> pages && pages.Contains(page))
            TabsControl.SelectedIndex = pages.IndexOf(page);
    }

    public void ClosePage(Page page)
    {
        if (TabsControl.Pages is not IList<Page> pages || !pages.Contains(page))
            return;
        RequestCloseOnce(page);
        _ = pages.Remove(page);
        SyncSelectedIndex(pages);
    }

    private void RequestCloseOnce(Control page)
    {
        if (!_closedPages.TryAdd(page, _ClosedSentinel))
            return;
        var args = new RoutedEventArgs(ViewModelDisposal.RequestDisposeEvent, page);
        page.RaiseEvent(args);
        if (!args.Handled)
            DisposeTab(page);
    }

    private void SyncSelectedIndex(IList<Page> pages)
    {
        if (TabsControl.SelectedPage is not { } selectedPage)
            return;

        var index = pages.IndexOf(selectedPage);
        if (index < 0)
            return;

        if (TabsControl.SelectedIndex != index)
            TabsControl.SelectedIndex = index;

        if (TabsControl.FindDescendantOfType<DragTabControl>() is not { } dragTabControl)
            return;

        if (dragTabControl.ContainerFromIndex(index) is TabsViewItem { IsSelected: false } selectedItem)
            selectedItem.SetCurrentValue(SelectingItemsControl.IsSelectedProperty, true);

        if (TabsControl.SelectedIndex != index && dragTabControl.SelectedIndex == index)
        {
            _syncingSelection = true;
            try
            {
                dragTabControl.RaiseEvent(new SelectionChangedEventArgs(
                    SelectingItemsControl.SelectionChangedEvent,
                    Array.Empty<object>(),
                    Array.Empty<object>()));
            }
            finally
            {
                _syncingSelection = false;
            }
        }
    }

    private void OnTabsControlSelectionChangedBubble(object? sender, SelectionChangedEventArgs e)
    {
        if (_syncingSelection)
            e.Handled = true;
    }

    public void CloseAllPages()
    {
        foreach (var page in Pages)
            ClosePage(page);
    }

    public void ReloadNavigation() => RebuildNavigation();

    private void RebuildNavigation()
    {
        _navigationConfiguration = NavigationYamlParser.ParseOrDefault(App.AppViewModel.NavigationMenuYamlText);
        HeaderNavigationItems.Clear();
        FooterNavigationItems.Clear();
        foreach (var item in _navigationConfiguration.HeaderItems)
            HeaderNavigationItems.Add(item);
        foreach (var item in _navigationConfiguration.FooterItems)
            FooterNavigationItems.Add(item);
        CanCreateNewTab = _navigationConfiguration.NewTabPage is not null;
    }

    private static void OpenNavigationItem(Control? control) => _ = TryOpenNavigationItem(control, openNew: false);

    private static bool TryOpenNavigationItem(Control? control, bool openNew)
    {
        if (control is not { DataContext: NavigationPageItem { PageType: { } type } }
            || TopLevel.GetTopLevel(control) is not { ViewContainer: { } viewContainer })
            return false;

        if (!openNew
            && viewContainer is TabViewContainer tabViewContainer
            && tabViewContainer.TrySelectPage(type))
            return true;

        viewContainer.NavigateTo((Page) Activator.CreateInstance(type)!);
        return true;
    }

    private bool TrySelectPage(Type pageType)
    {
        if (TabsControl.Pages is not IList<Page> pages)
            return false;

        if (TabsControl.SelectedPage?.GetType() == pageType)
            return true;

        for (var index = pages.Count - 1; index >= 0; --index)
        {
            if (pages[index].GetType() != pageType)
                continue;

            TabsControl.SelectedIndex = index;
            return true;
        }

        return false;
    }

    private static void RegisterNavigationItemInputHandlers<T>() where T : Control
    {
        PointerReleasedEvent.AddClassHandler<T>(NavigationItem_OnPointerReleased, RoutingStrategies.Bubble, handledEventsToo: true);
        ContextRequestedEvent.AddClassHandler<T>(NavigationItem_OnContextRequested, RoutingStrategies.Bubble, handledEventsToo: true);
    }

    private static void NavigationItem_OnPointerReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (e.InitialPressMouseButton is MouseButton.Middle
            && sender is Control control
            && IsNavigationItemControl(control)
            && TryOpenNavigationItem(control, openNew: true))
            e.Handled = true;
    }

    private static void NavigationItem_OnContextRequested(object? sender, ContextRequestedEventArgs e)
    {
        if (sender is Control control
            && IsNavigationItemControl(control)
            && TryOpenNavigationItem(control, openNew: true))
            e.Handled = true;
    }

    private static bool IsNavigationItemControl(Control control) => control switch
    {
        Button { Command: { } command } => ReferenceEquals(command, OpenNavigationItemCommand),
        MenuItem { Command: { } command } => ReferenceEquals(command, OpenNavigationItemCommand),
        _ => false
    };

    private static void TabsViewItem_OnContextRequested(object? sender, ContextRequestedEventArgs e)
    {
        if (sender is not TabsViewItem tabItem
            || (tabItem.DataContext as Page ?? tabItem.Content as Page) is not { } contextPage
            || TopLevel.GetTopLevel(tabItem)?.ViewContainer is not TabViewContainer container
            || container.TabsControl.Pages is not IList<Page> pages
            || !pages.Contains(contextPage))
            return;

        var snapshot = pages.ToArray();
        var menu = new ContextMenu
        {
            ItemsSource = new[]
            {
                CreateTabCloseMenuItem(container, contextPage, snapshot, TabCloseScope.Others),
                CreateTabCloseMenuItem(container, contextPage, snapshot, TabCloseScope.Left),
                CreateTabCloseMenuItem(container, contextPage, snapshot, TabCloseScope.Right)
            }
        };
        tabItem.ContextMenu = menu;
        menu.Open(tabItem);
        e.Handled = true;
    }

    private static MenuItem CreateTabCloseMenuItem(
        TabViewContainer container,
        Page contextPage,
        IReadOnlyList<Page> pages,
        TabCloseScope scope)
    {
        var item = new MenuItem
        {
            Header = I18NManager.GetResource(scope switch
            {
                TabCloseScope.Others => MainPageResources.TabContextMenu.CloseOtherTabs,
                TabCloseScope.Left => MainPageResources.TabContextMenu.CloseTabsToLeft,
                TabCloseScope.Right => MainPageResources.TabContextMenu.CloseTabsToRight,
                _ => throw new ArgumentOutOfRangeException(nameof(scope), scope, null)
            }),
            IsEnabled = TabClosePlanner.GetTargets(pages, contextPage, scope).Count is not 0
        };
        item.Click += (_, _) => container.CloseTabs(contextPage, scope);
        return item;
    }

    private void CloseTabs(Page contextPage, TabCloseScope scope)
    {
        if (TabsControl.Pages is not IList<Page> pages || !pages.Contains(contextPage))
            return;

        TabsControl.SelectedIndex = pages.IndexOf(contextPage);
        // 先固定关闭目标，避免移除页面时索引变化导致关闭范围漂移。
        var targets = TabClosePlanner.GetTargets([.. pages], contextPage, scope);
        foreach (var target in targets)
        {
            // 复用单标签关闭的释放事件，让页面有机会处理自己的 ViewModel 生命周期。
            ClosePage(target);
        }
    }

    private void TabsView_OnAddTabButtonClick(TabsView sender, EventArgs e)
    {
        if (_navigationConfiguration.NewTabPage is { PageType: { } type })
            NavigateTo((Page) Activator.CreateInstance(type)!);
    }

    private void OpenMyPage_OnClick(object? sender, RoutedEventArgs e)
    {
        this.CreateUserPage(PixevalSettings.MyId);
    }

    private void SwitchAccount_OnClicked(object? sender, RoutedEventArgs e)
    {
        TopLevel.GetTopLevel(this)?.ViewContainer?.NavigateTo(new LoginPage());
    }

    private void TabsView_OnTabClosed(TabsView sender, TabClosedEventArgs e)
    {
        if (e.Item is Control control)
            RequestCloseOnce(control);
        if (sender.Pages is IList<Page> pages)
            SyncSelectedIndex(pages);
    }

    private void OnViewModelDisposal(object? sender, ViewModelDisposalEventArgs e)
    {
        if (e.Source is not Control source || TabsControl.Pages is not IReadOnlyCollection<Page> pages)
            return;

        var page = source is Page sourcePage && pages.Contains(sourcePage)
            ? sourcePage
            : source.GetLogicalAncestors().OfType<Page>().FirstOrDefault(pages.Contains);
        if (page is null)
            return;

        ViewModelDisposal.Register(page, e.Disposable);
        e.Handled = true;
    }

    private static void OnRequestDispose(object? sender, RoutedEventArgs e)
    {
        if (e.Source is not Control control)
            return;
        DisposeTab(control);
        e.Handled = true;
    }

    private static void DisposeTab(Control tabItem)
    {
        ViewModelDisposal.Dispose(tabItem);
    }

    /// <summary>
    /// Custom <see cref="IInterTabClient"/> that creates new <see cref="Window"/>
    /// instances with a fresh <see cref="TabViewContainer"/> for tab tear-off.
    /// </summary>
    private sealed class PixevalInterTabClient : IInterTabClient
    {
        public TabsHost GetNewHost(InterTabController controller, TabsHost host)
        {
            var container = new TabViewContainer();
            var window = new Window { Content = container }.Fork(host.Window);
            container.SetInterTabController(true);

            return new TabsHost(window, container.TabsControl);
        }
    }
}
