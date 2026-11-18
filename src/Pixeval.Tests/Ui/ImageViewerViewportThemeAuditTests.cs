using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Animation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Platform;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using ComposeAnimation;
using Mako.Model;
using Material3Expressive.Components;
using Material3Expressive.Tokens;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Controls;
using Pixeval.Models.Options;
using Pixeval.ViewModels;
using Pixeval.ViewModels.Viewers;
using Pixeval.Views.Viewers;
using SkiaSharp;
using SmoothScroll.Avalonia.Controls;
using SmoothScroll.Avalonia.Interaction;
using ImagePanel = Pixeval.Controls.VirtualizingStackPanel;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class ImageViewerViewportThemeAuditTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    [DataRow(false, Orientation.Horizontal)]
    [DataRow(false, Orientation.Vertical)]
    [DataRow(true, Orientation.Horizontal)]
    [DataRow(true, Orientation.Vertical)]
    public Task SwipeViewportThemeScrollBarGestureAndTransitionAudit(bool dark, Orientation initialDirection) =>
        UiTestSession.RunAsync(TestContext, _ => RunSwipeAuditAsync(dark, initialDirection));

    [TestMethod]
    [DataRow(false, Orientation.Horizontal)]
    [DataRow(false, Orientation.Vertical)]
    [DataRow(true, Orientation.Horizontal)]
    [DataRow(true, Orientation.Vertical)]
    public Task ContinuousViewportScrollBarVirtualizationAndThemeAudit(bool dark, Orientation initialDirection) =>
        UiTestSession.RunAsync(TestContext, _ => RunContinuousAuditAsync(dark, initialDirection));

    private static async Task RunSwipeAuditAsync(bool dark, Orientation initialDirection)
    {
        var theme = dark ? ThemeVariant.Dark : ThemeVariant.Light;
        using var fixture = new IllustrationReaderFixture();
        const string page0Uri = "https://i.pximg.net/m3e/p15-02-swipe-0.png";
        const string page1Uri = "https://i.pximg.net/m3e/p15-02-swipe-1.png";
        const string page2Uri = "https://i.pximg.net/m3e/p15-02-swipe-2.png";
        fixture.Http.ImageResponses[page0Uri] = SolidMarkerImage(1200, 600, SKColors.Red);
        fixture.Http.ImageResponses[page1Uri] = SolidMarkerImage(900, 1200, SKColors.Cyan);
        fixture.Http.ImageResponses[page2Uri] = SolidMarkerImage(1200, 800, SKColors.Magenta);

        var settings = App.AppViewModel.AppSettings.BrowsingExperienceSettings;
        settings.BrowseMode = BrowseMode.Swipe;
        settings.BrowseDirection = initialDirection;

        var work = IllustrationReaderFixture.Sample(996501, 3) with
        {
            Width = 1200,
            Height = 600,
            MetaPages =
            [
                MetaPageWithUri(page0Uri),
                MetaPageWithUri(page1Uri),
                MetaPageWithUri(page2Uri)
            ]
        };

        var model = new IllustrationViewerPageViewModel(new IllustrationItemViewModel(work), false);
        var page = new IllustrationViewerPage(model);
        var host = new PageTestHost { Content = page };
        var window = new Window
        {
            Width = 900,
            Height = 700,
            RequestedThemeVariant = theme,
            Content = host.Shell
        };

        List<Exception> animationFailures = [];
        window.ApplyStyling();
        var scope = AnimationScope.GetRoot(window);
        scope.AnimationFailed += (_, args) => animationFailures.Add(args.Exception);

        try
        {
            window.Show();
            await UntilAsync(() => model.CurrentImage?.CurrentPage?.LoadSuccessfully is true);

            var wrapper = page.FindControl<ImageViewerWrapper>("I")!;
            Assert.IsTrue(wrapper.IsSwipeMode);
            var swipeViewer = wrapper.SwipeImageViewer!;
            var swipeContent = swipeViewer.FindControl<SwipeControl>("SwipeContent")!;
            var images = model.CurrentImage!.Images.ToArray();

            await UntilAsync(() =>
                swipeViewer.CurrentPage is { ViewerScrollView: { Viewport: { Width: > 0, Height: > 0 } } scroll, ImageViewer: { Opacity: 1 } }
                && Math.Abs(scroll.ZoomFactor - SingleImageViewer.GetPixelScale(scroll.Viewport, new Size(1200, 600))) < 0.001);
            await RenderAsync(window);

            var singleViewer = swipeViewer.CurrentPage!;
            Assert.IsTrue(singleViewer.UseScrollView);
            var scrollView = singleViewer.ViewerScrollView!;

            var (hBar, vBar) = AssertViewerScrollViewAndMaterialScrollBars(scrollView, theme);
            AssertGestureBindingsMatch(scrollView.GestureBindings, ImageViewerScrollGestureProfiles.Paging, "Swipe Paging");

            var expectedFitZoom = SingleImageViewer.GetPixelScale(scrollView.Viewport, new Size(1200, 600));
            Assert.IsLessThan(1.0, expectedFitZoom, "Test image must exceed viewport so fit zoom differs from 1.0.");
            Assert.AreEqual(expectedFitZoom, scrollView.ZoomFactor, 0.001);
            Assert.AreEqual(expectedFitZoom, images[0].ZoomFactor, 0.001);
            Assert.AreEqual(default, scrollView.Offset);
            Assert.IsFalse(hBar.IsVisible);
            Assert.IsFalse(vBar.IsVisible);

            AssertSwipeInitialCentering(window, scrollView);
            AssertPageSlideOrientation(swipeContent, initialDirection);

            var viewportBeforeZoom = scrollView.Viewport;
            var hitPoint = FindScrollViewHitPoint(window, scrollView);
            await ZoomInUntilOverflowAsync(window, scrollView, hitPoint);

            Assert.IsGreaterThan(1.5, scrollView.ZoomFactor, "MouseWheel in Paging profile must zoom in.");
            Assert.IsGreaterThan(40d, scrollView.ScrollBarMaximum.X);
            Assert.IsGreaterThan(40d, scrollView.ScrollBarMaximum.Y);
            Assert.AreEqual(viewportBeforeZoom.Width, scrollView.Viewport.Width, 0.5, "Overlay scrollbars must not shrink Viewport width.");
            Assert.AreEqual(viewportBeforeZoom.Height, scrollView.Viewport.Height, 0.5, "Overlay scrollbars must not shrink Viewport height.");

            Assert.IsTrue(hBar.IsVisible);
            Assert.IsTrue(vBar.IsVisible);
            AssertMaterialScrollBarAppearance(hBar, theme, Orientation.Horizontal);
            AssertMaterialScrollBarAppearance(vBar, theme, Orientation.Vertical);
            AssertOverlayScrollBarsDoNotOverlap(hBar, vBar, scrollView);

            // Hover over an exposed portion of the horizontal M3E scrollbar and verify hover state without animation errors.
            var hBarHoverPoint = FindControlHitPoint(window, hBar);
            window.MouseMove(hBarHoverPoint);
            await RenderAsync(window);
            Assert.IsTrue(hBar.IsPointerOver);
            window.MouseMove(new Point(2, 2));
            await RenderAsync(window);

            // Pan via left drag while zoomed and verify no unintended page flip occurs.
            var offsetBeforePan = scrollView.Offset;
            await DragAsync(window, scrollView, hitPoint, new Vector(-120, -90));
            Assert.IsGreaterThan(offsetBeforePan.X + 20, scrollView.Offset.X);
            Assert.IsGreaterThan(offsetBeforePan.Y + 20, scrollView.Offset.Y);
            Assert.AreEqual(0, model.CurrentPageIndex, "Zoomed drag pan must not flip the active page.");
            Assert.AreEqual(0, swipeContent.SelectedIndex);

            // Shift+MouseWheel horizontal scroll + ScrollBar PageUp click must stay on page 0.
            var offsetBeforeScroll = scrollView.Offset;
            window.MouseWheel(hitPoint, new Vector(0, -1), RawInputModifiers.Shift);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);
            var pageUp = hBar.GetVisualDescendants().OfType<RepeatButton>().Single(b => b.Name is "PART_PageUpButton");
            var pageUpPoint = FindControlHitPoint(window, pageUp);
            window.MouseMove(pageUpPoint);
            window.MouseDown(pageUpPoint, MouseButton.Left);
            window.MouseUp(pageUpPoint, MouseButton.Left);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);

            Assert.AreNotEqual(offsetBeforeScroll, scrollView.Offset);
            Assert.AreEqual(scrollView.Offset.X, hBar.Value, 0.5);
            Assert.AreEqual(scrollView.Offset.Y, vBar.Value, 0.5);
            Assert.AreEqual(0, model.CurrentPageIndex, "Zoomed wheel/scrollbar scroll must not flip the active page.");
            Assert.AreEqual(0, swipeContent.SelectedIndex);

            // Verify PageTransition forward navigation (0 -> 1).
            model.CurrentImage.SelectedPageIndex = 1;
            Assert.IsFalse(swipeContent.IsTransitionReversed);
            await Task.Delay(350);
            await UntilAsync(() => images[1].LoadSuccessfully && ReferenceEquals(swipeViewer.CurrentPage?.DataContext, images[1]));
            await RenderAsync(window);

            // Toggle BrowseDirection live and verify SwipeControl.PageTransition axis updates.
            var toggledDirection = initialDirection is Orientation.Horizontal ? Orientation.Vertical : Orientation.Horizontal;
            swipeViewer.BrowseDirection = toggledDirection;
            AssertPageSlideOrientation(swipeContent, toggledDirection);

            // Verify PageTransition backward navigation (1 -> 0) with updated axis.
            model.CurrentImage.SelectedPageIndex = 0;
            Assert.IsTrue(swipeContent.IsTransitionReversed);
            await Task.Delay(350);
            await UntilAsync(() => ReferenceEquals(swipeViewer.CurrentPage?.DataContext, images[0]));
            await RenderAsync(window);

            // Restore initial direction and zoom in again to verify live theme switch updates M3E ScrollBar colors.
            swipeViewer.BrowseDirection = initialDirection;
            AssertPageSlideOrientation(swipeContent, initialDirection);

            singleViewer = swipeViewer.CurrentPage!;
            scrollView = singleViewer.ViewerScrollView!;
            hitPoint = FindScrollViewHitPoint(window, scrollView);
            await ZoomInUntilOverflowAsync(window, scrollView, hitPoint);

            (hBar, vBar) = AssertViewerScrollViewAndMaterialScrollBars(scrollView, theme);
            Assert.IsTrue(hBar.IsVisible && vBar.IsVisible);
            var previousUnhover = ScrollBarAppearance.GetUnhoverColor(vBar);

            var oppositeTheme = dark ? ThemeVariant.Light : ThemeVariant.Dark;
            window.RequestedThemeVariant = oppositeTheme;
            await RenderAsync(window);
            await WaitForScrollBarThumbColorAsync(hBar);
            await WaitForScrollBarThumbColorAsync(vBar);

            AssertMaterialScrollBarAppearance(hBar, oppositeTheme, Orientation.Horizontal);
            AssertMaterialScrollBarAppearance(vBar, oppositeTheme, Orientation.Vertical);
            Assert.AreNotEqual(previousUnhover, ScrollBarAppearance.GetUnhoverColor(vBar), "M3E ScrollBar colors must update when theme changes.");
            Assert.AreEqual(viewportBeforeZoom.Width, scrollView.Viewport.Width, 0.5);
            Assert.AreEqual(viewportBeforeZoom.Height, scrollView.Viewport.Height, 0.5);

            Assert.IsEmpty(animationFailures, "AnimationScope must record zero failures during Swipe viewport audit.");

            AssertClosedCleanly(
                host,
                page,
                model,
                images,
                window,
                closeViaTab: initialDirection is Orientation.Horizontal,
                () => Assert.IsNull(swipeViewer.CurrentPage));

            Assert.IsEmpty(animationFailures);
            Assert.IsTrue(fixture.Http.UnexpectedRequests.IsEmpty);
        }
        finally
        {
            window.Close();
        }
    }

    private static async Task RunContinuousAuditAsync(bool dark, Orientation initialDirection)
    {
        var theme = dark ? ThemeVariant.Dark : ThemeVariant.Light;
        using var fixture = new IllustrationReaderFixture();
        const string firstUri = "https://i.pximg.net/m3e/p15-02-continuous-first.png";
        const string middleUri = "https://i.pximg.net/m3e/p15-02-continuous-middle.png";
        const string lastUri = "https://i.pximg.net/m3e/p15-02-continuous-last.png";
        fixture.Http.ImageResponses[firstUri] = SolidMarkerImage(600, 600, SKColors.Red);
        fixture.Http.ImageResponses[middleUri] = SolidMarkerImage(600, 600, SKColors.RoyalBlue);
        fixture.Http.ImageResponses[lastUri] = SolidMarkerImage(600, 600, SKColors.LimeGreen);

        var settings = App.AppViewModel.AppSettings.BrowsingExperienceSettings;
        settings.BrowseMode = BrowseMode.Continuous;
        settings.BrowseDirection = initialDirection;

        const int pageCount = 10;
        var metaPages = Enumerable.Range(0, pageCount).Select(index => index switch
        {
            0 => MetaPageWithUri(firstUri),
            pageCount - 1 => MetaPageWithUri(lastUri),
            _ => MetaPageWithUri(middleUri)
        }).ToArray();

        var work = IllustrationReaderFixture.Sample(996502, pageCount) with
        {
            Width = 600,
            Height = 600,
            MetaPages = metaPages
        };

        var model = new IllustrationViewerPageViewModel(new IllustrationItemViewModel(work), false);
        var page = new IllustrationViewerPage(model);
        var host = new PageTestHost { Content = page };
        var window = new Window
        {
            Width = 900,
            Height = 700,
            RequestedThemeVariant = theme,
            Content = host.Shell
        };

        List<Exception> animationFailures = [];
        window.ApplyStyling();
        var scope = AnimationScope.GetRoot(window);
        scope.AnimationFailed += (_, args) => animationFailures.Add(args.Exception);

        var wrapper = page.FindControl<ImageViewerWrapper>("I")!;
        Assert.IsFalse(wrapper.IsSwipeMode);
        var continuous = (ContinuousImageViewer) wrapper.ImageViewer;
        var scrollView = continuous.FindControl<ScrollView>("ViewerScrollView")!;
        var itemsControl = continuous.FindControl<ItemsControl>("ImageItemsControl")!;

        var preparedEvents = 0;
        var clearingEvents = 0;
        HashSet<Control> activeAnchors = [];
        HashSet<Control> clearedContainers = [];
        Control[]? lastAnchorCandidates = null;

        itemsControl.ContainerPrepared += (_, e) =>
        {
            preparedEvents++;
            activeAnchors.Add(e.Container);
            clearedContainers.Remove(e.Container);
        };
        itemsControl.ContainerClearing += (_, e) =>
        {
            clearingEvents++;
            activeAnchors.Remove(e.Container);
            clearedContainers.Add(e.Container);
        };
        scrollView.AnchorRequested += (_, e) => lastAnchorCandidates = [.. e.AnchorCandidates];

        try
        {
            window.Show();
            await UntilAsync(() => model.CurrentImage?.Images.Take(2).All(static image => image.LoadSuccessfully) is true);
            await RenderAsync(window);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);

            var images = model.CurrentImage!.Images.ToArray();
            var panel = (ImagePanel) itemsControl.ItemsPanelRoot!;

            AssertContinuousConfiguration(continuous, scrollView, panel, initialDirection, theme);
            AssertContinuousItemSingleViewersUsePlainMode(itemsControl);

            Assert.IsGreaterThan(0, preparedEvents);
            Assert.AreEqual(0, panel.FirstRealizedIndex);
            Assert.IsLessThan(pageCount - 1, panel.LastRealizedIndex, "VirtualizingStackPanel must realize only viewport-near pages initially.");
            Assert.IsNull(itemsControl.ContainerFromIndex(pageCount - 1));
            AssertActiveAnchorsMatchRealized(itemsControl, panel, activeAnchors);
            AssertContinuousPageBoundsWithinViewport(itemsControl, scrollView, panel);

            // Real MouseWheel scroll must follow initial BrowseDirection.
            var hitPoint = FindScrollViewHitPoint(window, scrollView);
            window.MouseWheel(hitPoint, new Vector(0, -2));
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);
            AssertPrimaryAxisScrolled(scrollView, initialDirection);

            // Navigate to the final page and verify recycling + anchor candidate unregistration/registration.
            var selector = page.GetVisualDescendants().OfType<PagePreviewSlider>().Single();
            Assert.IsTrue(selector.Focus(NavigationMethod.Tab));
            Press(window, Key.End, PhysicalKey.End);
            await UntilAsync(() => model.CurrentPageIndex == pageCount - 1 && images[^1].LoadSuccessfully);
            await RenderAsync(window);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);

            // Ensure the final page is aligned inside the viewport after offscreen page sizes materialize.
            var maxOffset = initialDirection is Orientation.Horizontal
                ? new Vector(scrollView.ScrollBarMaximum.X, 0)
                : new Vector(0, scrollView.ScrollBarMaximum.Y);
            scrollView.ScrollTo(maxOffset, false);
            await RenderAsync(window);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);

            Assert.IsGreaterThan(0, clearingEvents, "Scrolling far pages must clear and unregister earlier containers.");
            Assert.IsNull(itemsControl.ContainerFromIndex(0), "First page container must be recycled when scrolled to the end.");
            Assert.IsGreaterThan(0, panel.FirstRealizedIndex);
            Assert.AreEqual(pageCount - 1, panel.LastRealizedIndex);
            Assert.IsNotNull(itemsControl.ContainerFromIndex(pageCount - 1));
            AssertActiveAnchorsMatchRealized(itemsControl, panel, activeAnchors);
            AssertContinuousPageBoundsWithinViewport(itemsControl, scrollView, panel);

            // Trigger ScrollPresenter anchor selection and verify only realized candidates are registered.
            lastAnchorCandidates = null;
            scrollView.ScrollPresenter!.InvalidateArrange();
            await RenderAsync(window);
            Assert.IsNotNull(lastAnchorCandidates);
            Assert.IsNotEmpty(lastAnchorCandidates);
            Assert.IsTrue(lastAnchorCandidates.All(activeAnchors.Contains), "AnchorRequested must receive only currently registered realized candidates.");
            Assert.IsFalse(lastAnchorCandidates.Any(clearedContainers.Contains), "Cleared containers must stay unregistered from ScrollView.");
            Assert.IsNotNull(scrollView.CurrentAnchor);
            Assert.IsTrue(activeAnchors.Contains(scrollView.CurrentAnchor));

            // Return to page 0 and verify live BrowseDirection toggle updates scrollbars, gestures, and orientation.
            Assert.IsTrue(selector.Focus(NavigationMethod.Tab));
            Press(window, Key.Home, PhysicalKey.Home);
            await UntilAsync(() => model.CurrentPageIndex == 0 && scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);

            var toggledDirection = initialDirection is Orientation.Horizontal ? Orientation.Vertical : Orientation.Horizontal;
            continuous.BrowseDirection = toggledDirection;
            await RenderAsync(window);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);

            AssertContinuousConfiguration(continuous, scrollView, panel, toggledDirection, theme);
            AssertContinuousItemSingleViewersUsePlainMode(itemsControl);
            AssertContinuousPageBoundsWithinViewport(itemsControl, scrollView, panel);

            // Real MouseWheel after live toggle must scroll along the new primary axis.
            hitPoint = FindScrollViewHitPoint(window, scrollView);
            window.MouseWheel(hitPoint, new Vector(0, -2));
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await RenderAsync(window);
            AssertPrimaryAxisScrolled(scrollView, toggledDirection);

            // Live theme switch must update M3E ScrollBar colors without altering viewport or page bounds.
            var viewportBeforeThemeSwitch = scrollView.Viewport;
            var (hBarBefore, vBarBefore) = AssertViewerScrollViewAndMaterialScrollBars(scrollView, theme);
            var activeBarBefore = toggledDirection is Orientation.Horizontal ? hBarBefore : vBarBefore;
            var previousUnhover = ScrollBarAppearance.GetUnhoverColor(activeBarBefore);

            var oppositeTheme = dark ? ThemeVariant.Light : ThemeVariant.Dark;
            window.RequestedThemeVariant = oppositeTheme;
            await RenderAsync(window);
            await WaitForScrollBarThumbColorAsync(toggledDirection is Orientation.Horizontal ? hBarBefore : vBarBefore);

            AssertContinuousConfiguration(continuous, scrollView, panel, toggledDirection, oppositeTheme);
            var (hBarAfter, vBarAfter) = AssertViewerScrollViewAndMaterialScrollBars(scrollView, oppositeTheme);
            var activeBarAfter = toggledDirection is Orientation.Horizontal ? hBarAfter : vBarAfter;
            Assert.AreNotEqual(previousUnhover, ScrollBarAppearance.GetUnhoverColor(activeBarAfter));
            Assert.AreEqual(viewportBeforeThemeSwitch.Width, scrollView.Viewport.Width, 0.5);
            Assert.AreEqual(viewportBeforeThemeSwitch.Height, scrollView.Viewport.Height, 0.5);
            AssertContinuousPageBoundsWithinViewport(itemsControl, scrollView, panel);

            // Toggle BrowseDirection back to initialDirection.
            continuous.BrowseDirection = initialDirection;
            await RenderAsync(window);
            await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
            await WaitForScrollBarThumbColorAsync(initialDirection is Orientation.Horizontal ? hBarAfter : vBarAfter);
            AssertContinuousConfiguration(continuous, scrollView, panel, initialDirection, oppositeTheme);

            Assert.IsEmpty(animationFailures, "AnimationScope must record zero failures during Continuous viewport audit.");

            AssertClosedCleanly(
                host,
                page,
                model,
                images,
                window,
                closeViaTab: initialDirection is Orientation.Horizontal,
                () => Assert.IsNull(continuous.CurrentPage));

            Assert.IsEmpty(animationFailures);
            Assert.IsTrue(fixture.Http.UnexpectedRequests.IsEmpty);
        }
        finally
        {
            window.Close();
        }
    }

    private static void AssertContinuousConfiguration(
        ContinuousImageViewer continuous,
        ScrollView scrollView,
        ImagePanel panel,
        Orientation direction,
        ThemeVariant theme)
    {
        var isHorizontal = direction is Orientation.Horizontal;
        Assert.AreEqual(direction, continuous.BrowseDirection);
        Assert.AreEqual(direction, panel.Orientation);
        Assert.AreEqual(isHorizontal, scrollView.IsHorizontalMeasureInfinite);
        Assert.AreEqual(!isHorizontal, scrollView.IsVerticalMeasureInfinite);
        Assert.AreEqual(isHorizontal ? ScrollBarVisibilityMode.Auto : ScrollBarVisibilityMode.Hidden, scrollView.HorizontalScrollBarVisibility);
        Assert.AreEqual(isHorizontal ? ScrollBarVisibilityMode.Hidden : ScrollBarVisibilityMode.Auto, scrollView.VerticalScrollBarVisibility);
        Assert.AreEqual(isHorizontal ? ScrollBarVisibilityMode.Visible : ScrollBarVisibilityMode.Hidden, scrollView.ComputedHorizontalScrollBarVisibility);
        Assert.AreEqual(isHorizontal ? ScrollBarVisibilityMode.Hidden : ScrollBarVisibilityMode.Visible, scrollView.ComputedVerticalScrollBarVisibility);

        AssertGestureBindingsMatch(
            scrollView.GestureBindings,
            isHorizontal ? ImageViewerScrollGestureProfiles.Horizontal : ImageViewerScrollGestureProfiles.Vertical,
            $"Continuous {direction}");

        var (hBar, vBar) = AssertViewerScrollViewAndMaterialScrollBars(scrollView, theme);
        Assert.AreEqual(isHorizontal, hBar.IsVisible, $"Horizontal scrollbar visibility mismatch for {direction}.");
        Assert.AreEqual(!isHorizontal, vBar.IsVisible, $"Vertical scrollbar visibility mismatch for {direction}.");
        if (isHorizontal)
            AssertMaterialScrollBarAppearance(hBar, theme, Orientation.Horizontal);
        else
            AssertMaterialScrollBarAppearance(vBar, theme, Orientation.Vertical);
    }

    private static void AssertContinuousItemSingleViewersUsePlainMode(ItemsControl itemsControl)
    {
        var realized = itemsControl.GetVisualDescendants().OfType<SingleImageViewer>().ToArray();
        Assert.IsNotEmpty(realized);
        foreach (var viewer in realized)
        {
            Assert.IsFalse(viewer.UseScrollView);
            Assert.IsNull(viewer.ViewerScrollView);
        }
    }

    private static void AssertActiveAnchorsMatchRealized(
        ItemsControl itemsControl,
        ImagePanel panel,
        IReadOnlySet<Control> activeAnchors)
    {
        var realized = Enumerable.Range(panel.FirstRealizedIndex, panel.LastRealizedIndex - panel.FirstRealizedIndex + 1)
            .Select(itemsControl.ContainerFromIndex)
            .Where(static container => container is not null)
            .Cast<Control>()
            .ToHashSet();

        Assert.AreEqual(realized.Count, activeAnchors.Count);
        Assert.IsTrue(realized.SetEquals(activeAnchors));
    }

    private static void AssertContinuousPageBoundsWithinViewport(
        ItemsControl itemsControl,
        ScrollView scrollView,
        ImagePanel panel)
    {
        var isHorizontal = panel.Orientation is Orientation.Horizontal;
        for (var i = panel.FirstRealizedIndex; i <= panel.LastRealizedIndex; i++)
        {
            if (itemsControl.ContainerFromIndex(i) is not { } container)
                continue;

            Assert.IsGreaterThan(0d, container.Bounds.Width);
            Assert.IsGreaterThan(0d, container.Bounds.Height);
            if (isHorizontal)
                Assert.IsLessThanOrEqualTo(scrollView.Viewport.Height + 1, container.Bounds.Height);
            else
                Assert.IsLessThanOrEqualTo(scrollView.Viewport.Width + 1, container.Bounds.Width);
        }
    }

    private static void AssertPrimaryAxisScrolled(ScrollView scrollView, Orientation direction)
    {
        if (direction is Orientation.Horizontal)
        {
            Assert.IsGreaterThan(0d, scrollView.Offset.X, "Horizontal Continuous wheel must scroll horizontally.");
            Assert.AreEqual(0d, scrollView.Offset.Y, 0.01);
        }
        else
        {
            Assert.IsGreaterThan(0d, scrollView.Offset.Y, "Vertical Continuous wheel must scroll vertically.");
            Assert.AreEqual(0d, scrollView.Offset.X, 0.01);
        }
    }

    private static (ScrollBar Horizontal, ScrollBar Vertical) AssertViewerScrollViewAndMaterialScrollBars(
        ScrollView scrollView,
        ThemeVariant theme)
    {
        Assert.AreSame(scrollView.FindResource("ViewerScrollViewTheme"), scrollView.Theme);
        Assert.AreSame(scrollView.FindResource("MaterialScrollViewTemplate"), scrollView.Template);

        var presenter = Assert.IsInstanceOfType<ScrollPresenter>(scrollView.ScrollPresenter);
        Assert.AreEqual(2, Grid.GetRowSpan(presenter));
        Assert.AreEqual(2, Grid.GetColumnSpan(presenter));
        Assert.AreEqual(scrollView.Bounds.Width, scrollView.Viewport.Width, 0.5);
        Assert.AreEqual(scrollView.Bounds.Height, scrollView.Viewport.Height, 0.5);

        var hBar = scrollView.GetVisualDescendants().OfType<ScrollBar>().Single(static b => b.Name is "PART_HorizontalScrollBar");
        var vBar = scrollView.GetVisualDescendants().OfType<ScrollBar>().Single(static b => b.Name is "PART_VerticalScrollBar");
        Assert.AreEqual(Orientation.Horizontal, hBar.Orientation);
        Assert.AreEqual(Orientation.Vertical, vBar.Orientation);
        Assert.AreEqual(8d, ScrollBarAppearance.GetThickness(hBar));
        Assert.AreEqual(8d, ScrollBarAppearance.GetThickness(vBar));
        Assert.IsTrue(scrollView.TryFindResource(MaterialTokens.Sys.Color.OnSurface, theme, out var onSurfaceObj));
        var onSurface = Assert.IsInstanceOfType<Color>(onSurfaceObj);
        var hUnhover = ScrollBarAppearance.GetUnhoverColor(hBar);
        var vUnhover = ScrollBarAppearance.GetUnhoverColor(vBar);
        Assert.AreEqual(onSurface.R, hUnhover.R);
        Assert.AreEqual(onSurface.G, hUnhover.G);
        Assert.AreEqual(onSurface.B, hUnhover.B);
        Assert.AreEqual(onSurface.R, vUnhover.R);
        Assert.AreEqual(onSurface.G, vUnhover.G);
        Assert.AreEqual(onSurface.B, vUnhover.B);
        return (hBar, vBar);
    }

    private static void AssertMaterialScrollBarAppearance(ScrollBar bar, ThemeVariant theme, Orientation orientation)
    {
        Assert.IsTrue(bar.IsVisible);
        Assert.IsGreaterThan(0d, bar.Bounds.Width);
        Assert.IsGreaterThan(0d, bar.Bounds.Height);
        Assert.AreEqual(8d, orientation is Orientation.Horizontal ? bar.Bounds.Height : bar.Bounds.Width, 0.5);

        var track = bar.GetVisualDescendants().OfType<Track>().Single(static t => t.Name is "PART_Track");
        Assert.AreEqual(orientation, track.Orientation);
        var thumb = bar.GetVisualDescendants().OfType<Thumb>().Single(static t => t.Name is "PART_Thumb");
        Assert.IsGreaterThan(0d, thumb.Bounds.Width);
        Assert.IsGreaterThan(0d, thumb.Bounds.Height);

        var thumbVisual = thumb.GetVisualDescendants().OfType<Border>().Single(static b => b.Name is "PART_ThumbVisual");
        var brush = Assert.IsInstanceOfType<ISolidColorBrush>(thumbVisual.Background);
        var unhover = ScrollBarAppearance.GetUnhoverColor(bar);
        Assert.AreEqual(unhover, brush.Color, $"Thumb color mismatch in {theme.Key} ({orientation}).");
    }

    private static void AssertOverlayScrollBarsDoNotOverlap(ScrollBar hBar, ScrollBar vBar, ScrollView scrollView)
    {
        var hBounds = TranslateBounds(hBar, scrollView);
        var vBounds = TranslateBounds(vBar, scrollView);
        Assert.IsLessThanOrEqualTo(vBounds.Left + 0.5, hBounds.Right);
        Assert.IsLessThanOrEqualTo(hBounds.Top + 0.5, vBounds.Bottom);
    }

    private static void AssertPageSlideOrientation(SwipeControl swipeContent, Orientation direction)
    {
        var slide = Assert.IsInstanceOfType<PageSlide>(swipeContent.PageTransition);
        var expected = direction is Orientation.Horizontal ? PageSlide.SlideAxis.Horizontal : PageSlide.SlideAxis.Vertical;
        Assert.AreEqual(expected, slide.Orientation);
    }

    private static void AssertGestureBindingsMatch(
        ScrollGestureBindings actual,
        ScrollGestureBindings expected,
        string label)
    {
        ScrollGesture[] gestures =
        [
            new(ScrollInputGesture.MouseWheel),
            new(ScrollInputGesture.MouseWheel, KeyModifiers.Shift),
            new(ScrollInputGesture.MouseWheel, KeyModifiers.Control),
            new(ScrollInputGesture.MouseLeftDrag),
            new(ScrollInputGesture.TouchDrag),
            new(ScrollInputGesture.TouchPinch)
        ];

        foreach (var gesture in gestures)
            Assert.AreEqual(expected[gesture], actual[gesture], $"{label}: gesture {gesture} mismatch.");
    }

    private static void AssertSwipeInitialCentering(Window window, ScrollView scrollView)
    {
        using var frame = window.CaptureRenderedFrame() ?? throw new InvalidOperationException("No swipe frame rendered.");
        var scrollRect = TranslateBounds(scrollView, window);
        var bounds = GetColorBounds(frame, scrollRect, static (r, g, b) => r > 220 && g < 30 && b < 30);
        var leftMargin = bounds.Left - scrollRect.Left;
        var rightMargin = scrollRect.Right - bounds.Right;
        var topMargin = bounds.Top - scrollRect.Top;
        var bottomMargin = scrollRect.Bottom - bounds.Bottom;
        Assert.IsLessThan(3.0, Math.Abs(leftMargin - rightMargin), $"Horizontal centering shifted: left={leftMargin}, right={rightMargin}");
        Assert.IsLessThan(3.0, Math.Abs(topMargin - bottomMargin), $"Vertical centering shifted: top={topMargin}, bottom={bottomMargin}");
    }

    private static Rect GetColorBounds(
        Avalonia.Media.Imaging.WriteableBitmap frame,
        Rect region,
        Func<byte, byte, byte, bool> predicate)
    {
        using var pixels = frame.Lock();
        var data = new byte[pixels.RowBytes * pixels.Size.Height];
        Marshal.Copy(pixels.Address, data, 0, data.Length);
        var rIndex = pixels.Format == PixelFormat.Bgra8888 ? 2 : 0;
        var bIndex = pixels.Format == PixelFormat.Bgra8888 ? 0 : 2;
        var left = pixels.Size.Width;
        var top = pixels.Size.Height;
        var right = -1;
        var bottom = -1;

        var startY = Math.Max(0, (int) Math.Floor(region.Top));
        var endY = Math.Min(pixels.Size.Height, (int) Math.Ceiling(region.Bottom));
        var startX = Math.Max(0, (int) Math.Floor(region.Left));
        var endX = Math.Min(pixels.Size.Width, (int) Math.Ceiling(region.Right));

        for (var y = startY; y < endY; y++)
            for (var x = startX; x < endX; x++)
            {
                var offset = (y * pixels.RowBytes) + (x * 4);
                if (!predicate(data[offset + rIndex], data[offset + 1], data[offset + bIndex]))
                    continue;

                left = Math.Min(left, x);
                top = Math.Min(top, y);
                right = Math.Max(right, x);
                bottom = Math.Max(bottom, y);
            }

        Assert.IsTrue(right >= left && bottom >= top, "Rendered marker pixels were not found inside the viewport.");
        return new(left, top, right - left + 1, bottom - top + 1);
    }

    private static async Task ZoomInUntilOverflowAsync(Window window, ScrollView scrollView, Point hitPoint)
    {
        for (var step = 0; step < 12 && (scrollView.ZoomFactor <= 1.5 || scrollView.ScrollBarMaximum.X <= 40 || scrollView.ScrollBarMaximum.Y <= 40); step++)
        {
            window.MouseWheel(hitPoint, new Vector(0, 2));
            await RenderAsync(window);
        }

        await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
        await RenderAsync(window);
    }

    private static void AssertClosedCleanly(
        PageTestHost host,
        IllustrationViewerPage page,
        IllustrationViewerPageViewModel model,
        IReadOnlyList<SingleViewerViewModel> images,
        Window window,
        bool closeViaTab,
        Action assertViewerCleared)
    {
        if (closeViaTab)
            host.Shell.ClosePage(page);
        else
            window.Close();

        Assert.IsNull(model.CurrentImage);
        assertViewerCleared();
        Assert.IsTrue(images.All(static image => !image.HasDisplayImage));

        if (closeViaTab)
            window.Close();

        Assert.AreEqual(0, host.Shell.Pages.Count);
    }

    private static Point FindScrollViewHitPoint(Window window, ScrollView scrollView)
    {
        var origin = scrollView.TranslatePoint(default, window)
            ?? throw new InvalidOperationException("ScrollView is detached.");
        return FindHitPoint(window, scrollView, new(origin, scrollView.Viewport), [0.5, 0.35, 0.65, 0.25, 0.75], [0.5, 0.35, 0.65, 0.25, 0.75]);
    }

    private static Point FindControlHitPoint(Window window, Control control) =>
        FindHitPoint(window, control, TranslateBounds(control, window), [0.1, 0.25, 0.5, 0.75, 0.9], [0.5, 0.25, 0.75]);

    private static Point FindHitPoint(
        Window window,
        Visual target,
        Rect bounds,
        ReadOnlySpan<double> xFractions,
        ReadOnlySpan<double> yFractions)
    {
        foreach (var y in yFractions)
            foreach (var x in xFractions)
            {
                var point = new Point(bounds.Left + (bounds.Width * x), bounds.Top + (bounds.Height * y));
                if (window.InputHitTest(point) is Visual hit
                    && (ReferenceEquals(hit, target) || hit.GetVisualAncestors().Contains(target)))
                    return point;
            }

        throw new InvalidOperationException($"No exposed hit-testable point found inside {target.GetType().Name}.");
    }

    private static async Task DragAsync(Window window, ScrollView scrollView, Point start, Vector movement)
    {
        window.MouseMove(start);
        window.MouseDown(start, MouseButton.Left);
        window.MouseMove(start, RawInputModifiers.LeftMouseButton);
        for (var step = 1; step <= 6; step++)
        {
            window.MouseMove(start + (movement * (step / 6d)), RawInputModifiers.LeftMouseButton);
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
            await Task.Delay(20);
        }

        await Task.Delay(120);
        window.MouseUp(start + movement, MouseButton.Left);
        await UntilAsync(() => scrollView.State == ScrollingInteractionState.Idle);
        await RenderAsync(window);
        window.MouseMove(new Point(1, 1));
    }

    private static Rect TranslateBounds(Control control, Visual root) =>
        new(
            control.TranslatePoint(default, root) ?? throw new InvalidOperationException($"Control {control.Name} is detached."),
            control.Bounds.Size);

    private static void Press(Window window, Key key, PhysicalKey physical, RawInputModifiers modifiers = RawInputModifiers.None)
    {
        window.KeyPress(key, modifiers, physical, null);
        window.KeyRelease(key, modifiers, physical, null);
    }

    private static Task WaitForScrollBarThumbColorAsync(ScrollBar bar)
    {
        var thumbVisual = bar.GetVisualDescendants().OfType<Border>().Single(static b => b.Name is "PART_ThumbVisual");
        return UntilAsync(() =>
            thumbVisual.Background is ISolidColorBrush brush
            && brush.Color == ScrollBarAppearance.GetUnhoverColor(bar));
    }

    private static async Task UntilAsync(Func<bool> condition)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);
        while (!condition())
        {
            if (DateTime.UtcNow > deadline)
                Assert.Fail("Timed out waiting for viewer viewport condition.");

            await Task.Delay(20);
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        }
    }

    private static async Task RenderAsync(Window window)
    {
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        await Task.Delay(80);
        window.UpdateLayout();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        using var frame = window.CaptureRenderedFrame();
        Assert.IsNotNull(frame);
    }

    private static MetaPage MetaPageWithUri(string uri) => new()
    {
        ImageUrls = new()
        {
            Original = uri,
            Medium = uri,
            Large = uri,
            SquareMedium = uri
        }
    };

    private static byte[] SolidMarkerImage(int width, int height, SKColor fill)
    {
        using var bitmap = new SKBitmap(width, height);
        bitmap.Erase(fill);
        using var image = SKImage.FromBitmap(bitmap);
        using var encoded = image.Encode(SKEncodedImageFormat.Png, 100);
        return encoded.ToArray();
    }
}
