// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Input;
using Avalonia.Controls;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.LogicalTree;
using Avalonia.Threading;
using CommunityToolkit.Mvvm.Input;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.Controls;
using Pixeval.Services.Media;
using Pixeval.Utilities;
using Pixeval.ViewModels;
using TabView.Avalonia;

namespace Pixeval.Views.Shell;

public sealed partial class TabViewContainer : ViewContainerBase
{
    private static IUiHost? Host;
    private static INavigationService? Navigation;

    private readonly IAppUpdateNotificationCoordinator _updateCoordinator;
    private readonly IUiHost _uiHost;
    private readonly IServiceProvider _services;
    private readonly INavigationService _navigation;
    private CancellationTokenSource? _loggingInHintCancellationTokenSource;

    public static ICommand OpenNavigationItemCommand { get; } = new RelayCommand<Control>(static control =>
    {
        if (control is not null && Host?.Container is TabViewContainer { DataContext: TabViewContainerViewModel vm })
            vm.OpenNavigationItem(control);
        else if (control?.DataContext is NavigationPageItem { PageType: { } type } && Navigation is { } navigation)
        {
            if (!navigation.TrySelectExisting(type))
                navigation.NavigateTo(type);
        }
    });

    static TabViewContainer()
    {
        RegisterNavigationItemInputHandlers<Button>();
        RegisterNavigationItemInputHandlers<MenuItem>();
        ContextRequestedEvent.AddClassHandler<TabsViewItem>(
            TabContextMenuHelper.AttachToTabsViewItem,
            RoutingStrategies.Bubble,
            handledEventsToo: true);
    }

    public TabViewContainer(
        IAppUpdateNotificationCoordinator updateCoordinator,
        IUiHost uiHost,
        INavigationService navigation,
        IServiceProvider services)
    {
        _services = services;
        UiServices.SetProvider(this, services);
        Source.SetImageProvider(this, services.GetService<IImageProviderService>());
        _updateCoordinator = updateCoordinator;
        _uiHost = uiHost;
        _navigation = navigation;
        Host = uiHost;
        Navigation = navigation;
        DataContext = ActivatorUtilities.CreateInstance<TabViewContainerViewModel>(services);
        InitializeComponent();

        AddHandler(ViewModelDisposal.ViewModelDisposalEvent, OnViewModelDisposal, RoutingStrategies.Bubble, handledEventsToo: true);
        AddHandler(ViewModelDisposal.RequestDisposeEvent, OnRequestDispose, RoutingStrategies.Bubble, handledEventsToo: true);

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
        TabsControl.InterTabController = set
            ? new InterTabController { InterTabClient = new PixevalInterTabClient(_updateCoordinator, _uiHost, _navigation, _services) }
            : null;
    }

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        if (TopLevel.GetTopLevel(this) is not { } topLevel)
            return;

        if (topLevel is Window window)
        {
            window.Closed -= OnWindowClosed;
            window.Closed += OnWindowClosed;
        }
        var imageProvider = _services.GetService<IImageProviderService>();
        Source.SetImageProvider(topLevel, imageProvider);
        Source.SetImageProvider(this, imageProvider);
        Manager = new WindowNotificationManager(topLevel)
        {
            MaxItems = 3,
            Position = NotificationPosition.BottomRight
        };
        FlushPendingNotifications();
        RegisterContentDialogHost(topLevel);
        _uiHost.Attach(this, topLevel);

        _ = _updateCoordinator.CheckAndNotifyUpdatesAsync();
    }

    protected override void OnDetachedFromVisualTree(Avalonia.VisualTreeAttachmentEventArgs e)
    {
        _uiHost.Detach(this);
        base.OnDetachedFromVisualTree(e);
    }

    public event EventHandler<Page>? PageOpened;

    public override void NavigateTo(Page page, bool removeCurrentPage = false)
    {
        if (TabsControl.Pages is not IList<Page> pages)
            throw new InvalidOperationException($"{nameof(TabsControl)} must use a mutable {nameof(TabsControl.Pages)} collection.");

        pages.Add(page);

        var selected = TabsControl.SelectedPage;
        TabsControl.SelectedIndex = pages.Count - 1;

        if (removeCurrentPage && selected is not null)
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
        if (Manager is { } manager)
        {
            manager.CloseAll();
            AdornerLayer.SetAdornedElement(manager, null);
            if (manager.Parent is Panel panel)
                _ = panel.Children.Remove(manager);
            Manager = null;
        }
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
        RequestClose(page);
        _ = pages.Remove(page);
    }

    private static void RequestClose(Control page)
    {
        var args = new RoutedEventArgs(ViewModelDisposal.RequestDisposeEvent, page);
        page.RaiseEvent(args);
        if (!args.Handled)
            ViewModelDisposal.Dispose(page);
    }

    public void CloseAllPages()
    {
        foreach (var page in Pages)
            ClosePage(page);
    }

    public void ReloadNavigation() => (DataContext as TabViewContainerViewModel)?.RebuildNavigation();

    public bool TrySelectPage(Type pageType)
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
            && TryOpenNewTab(control))
            e.Handled = true;
    }

    private static void NavigationItem_OnContextRequested(object? sender, ContextRequestedEventArgs e)
    {
        if (sender is Control control
            && IsNavigationItemControl(control)
            && TryOpenNewTab(control))
            e.Handled = true;
    }

    private static bool TryOpenNewTab(Control control)
    {
        if (Host?.Container is TabViewContainer { DataContext: TabViewContainerViewModel vm })
            return vm.TryOpenNavigationItem(control, openNew: true);

        if (control.DataContext is NavigationPageItem { PageType: { } type } && Navigation is { } navigation)
        {
            navigation.NavigateTo(type);
            return true;
        }

        return false;
    }

    private static bool IsNavigationItemControl(Control control) => control switch
    {
        Button { Command: { } command } => ReferenceEquals(command, OpenNavigationItemCommand),
        MenuItem { Command: { } command } => ReferenceEquals(command, OpenNavigationItemCommand),
        _ => false
    };

    private void TabsView_OnAddTabButtonClick(TabsView sender, EventArgs e) =>
        (DataContext as TabViewContainerViewModel)?.CreateNewTabCommand.Execute(null);

    private void TabsView_OnTabClosing(TabsView sender, TabClosingEventArgs e)
    {
        if (e.Item is not Control control || sender.Pages is not IReadOnlyCollection<Page> pages)
            return;

        if (sender.SelectedIndex < pages.Count - 1)
            sender.SelectedIndex++;
        else if (sender.SelectedIndex > 0)
            sender.SelectedIndex--;

        var args = new RoutedEventArgs(ViewModelDisposal.RequestDisposeEvent, control);
        control.RaiseEvent(args);
        if (!args.Handled)
        {
            ViewModelDisposal.Dispose(control);
            control.DataContext = null;
        }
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
        ViewModelDisposal.Dispose(control);
        e.Handled = true;
    }

    private sealed class PixevalInterTabClient(
        IAppUpdateNotificationCoordinator updateCoordinator,
        IUiHost uiHost,
        INavigationService navigation,
        IServiceProvider services) : IInterTabClient
    {
        public TabsHost GetNewHost(InterTabController controller, TabsHost host)
        {
            var container = new TabViewContainer(updateCoordinator, uiHost, navigation, services);
            var window = new Window { Content = container }.Fork(host.Window);
            container.SetInterTabController(true);
            window.Closed += static (sender, _) =>
            {
                if (sender is Window { Content: TabViewContainer c })
                {
                    foreach (var page in c.TabsControl.Pages ?? [])
                        ViewModelDisposal.Dispose(page);
                    if (c.DataContext is IDisposable disposable)
                        disposable.Dispose();
                    c.DataContext = null;
                }
            };

            return new TabsHost(window, container.TabsControl);
        }
    }
}
