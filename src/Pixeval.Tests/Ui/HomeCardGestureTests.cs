using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.VisualTree;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.AppManagement;
using Pixeval.Controls;
using Pixeval.Models.Home;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.Views.Home;
using static Pixeval.Tests.Ui.NovelReaderValidation;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class HomeCardGestureTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task DragHandlesUseGridCoordinatesAndPersistOnlyAcceptedBounds(bool dark) =>
        WithEditorAsync(dark, (window, grid, card) =>
        {
            var handles = card.FindControl<Panel>("ResizeHandlesLayer")!.Children.OfType<Border>()
                .ToDictionary(handle => (HomeCardEditAction) handle.Tag!);
            var corner = handles[HomeCardEditAction.ResizeTopLeft];
            AssertBrush(corner, corner.Background, MaterialTokens.Sys.Color.SurfaceContainerHigh);
            AssertBrush(corner, corner.BorderBrush, MaterialTokens.Sys.Color.Primary);
            var completed = new List<bool>();
            card.EditCompleted += (_, e) => completed.Add(e.HasChanged);
            var initial = new HomeCardBounds(1, 1, 1, 1);
            // Expand and shrink using every handle. Each accepted release updates the same YAML record.
            Drag(HomeCardEditAction.ResizeTopLeft, -1, -1, new(0, 0, 2, 2));
            Drag(HomeCardEditAction.ResizeTop, 0, 1, new(0, 1, 2, 1));
            Drag(HomeCardEditAction.ResizeLeft, 1, 0, initial);
            Drag(HomeCardEditAction.ResizeBottomRight, 1, 1, new(1, 1, 2, 2));
            Drag(HomeCardEditAction.ResizeBottom, 0, -1, new(1, 1, 2, 1));
            Drag(HomeCardEditAction.ResizeRight, -1, 0, initial);
            Drag(HomeCardEditAction.ResizeTopRight, 1, -1, new(1, 0, 2, 2));
            Drag(HomeCardEditAction.ResizeBottomLeft, -1, 1, new(0, 0, 3, 3));
            // Moving onto the occupied bottom-right cell is rejected. The top-left grid edge clamps.
            Drag(HomeCardEditAction.Move, 1, 1, new(0, 0, 3, 3));
            Drag(HomeCardEditAction.ResizeTopLeft, -1, -1, new(0, 0, 3, 3));
            Drag(HomeCardEditAction.ResizeBottomRight, -3, -3, new(0, 0, 1, 1));
            Drag(HomeCardEditAction.Move, 2, 1, new(2, 1, 1, 1));

            void Drag(HomeCardEditAction action, int dx, int dy, HomeCardBounds expected)
            {
                var before = HomeCardBounds.From(card.Card);
                var handle = handles.GetValueOrDefault(action);
                var start = handle is null ? BodyPoint(card, window) : handle.TranslatePoint(new Rect(handle.Bounds.Size).Center, window)!.Value;
                var end = Offset(grid, start, dx, dy);
                var previousCount = completed.Count;
                window.MouseMove(start);
                if (handle is not null)
                    AssertBrush(handle, handle.Background, MaterialTokens.Sys.Color.PrimaryContainer);
                var hit = window.InputHitTest(start) as Visual;
                Assert.IsTrue(hit is not null && (ReferenceEquals(hit, card) || card.IsVisualAncestorOf(hit)),
                    $"{action} at {start} hits {hit} instead of the card at {card.Bounds}");
                window.MouseDown(start, MouseButton.Left);
                Assert.IsTrue(card.IsSelected, action.ToString());
                if (handle is not null)
                {
                    Assert.IsTrue(handle.Classes.Contains("pressed"), $"Pointer reaches {action} at {start}");
                    AssertBrush(handle, handle.Background, MaterialTokens.Sys.Color.Primary);
                    AssertBrush(handle, handle.BorderBrush, MaterialTokens.Sys.Color.OnPrimary);
                }
                window.MouseMove(end, RawInputModifiers.LeftMouseButton);
                Assert.AreEqual(expected, VisualBounds(card), $"Preview for {action}");
                Assert.AreEqual(before, HomeCardBounds.From(card.Card), "Other settings saves must not publish an active drag.");
                Assert.AreEqual(before, SavedBounds(card), "Previews must not overwrite the last committed layout.");
                window.MouseUp(end, MouseButton.Left);
                window.UpdateLayout();
                Assert.AreEqual(previousCount + 1, completed.Count);
                Assert.AreEqual(before != expected, completed[^1]);
                Assert.AreEqual(expected, SavedBounds(card));
                Assert.AreEqual(expected, VisualBounds(card));
                Assert.IsFalse(handle?.Classes.Contains("pressed") ?? false);
            }
        });

    [TestMethod]
    public Task LosingCaptureKeepsTheNewOwnerAndConflictingReleasesCannotOverlapCards() =>
        WithEditorAsync(false, (window, grid, card) =>
        {
            var otherCard = grid.Children.OfType<HomePageCardControl>().Single(control => control != card);
            var start = BodyPoint(card, window);
            var moved = Offset(grid, start, 1, 0);
            IPointer? pointer = null;
            card.AddHandler(InputElement.PointerPressedEvent, (_, e) => pointer = e.Pointer,
                RoutingStrategies.Bubble, handledEventsToo: true);
            window.MouseDown(start, MouseButton.Left);
            window.MouseMove(moved, RawInputModifiers.LeftMouseButton);
            Assert.IsNotNull(pointer);
            pointer.Capture(grid);
            Assert.AreSame(grid, pointer.Captured, "Finishing the old edit must not release the new owner's capture.");
            window.MouseUp(moved, MouseButton.Left);
            var firstCommitted = new HomeCardBounds(2, 1, 1, 1);
            Assert.AreEqual(firstCommitted, SavedBounds(card));
            window.UpdateLayout();

            var completions = new List<(HomePageCardControl Card, bool Changed)>();
            foreach (var control in new[] { card, otherCard })
                control.EditCompleted += (_, e) => completions.Add((control, e.HasChanged));
            var otherStart = BodyPoint(otherCard, window);
            start = BodyPoint(card, window);
            using var first = window.TouchBegin(start);
            using var second = window.TouchBegin(otherStart);
            var firstEnd = Offset(grid, start, 0, 1);
            var secondEnd = Offset(grid, otherStart, -1, -1);
            var sharedDestination = new HomeCardBounds(2, 2, 1, 1);
            window.TouchMove(first, firstEnd);
            window.TouchMove(second, secondEnd);
            Assert.AreEqual(sharedDestination, VisualBounds(card));
            Assert.AreEqual(sharedDestination, VisualBounds(otherCard));
            window.TouchEnd(first, firstEnd);
            window.TouchEnd(second, secondEnd);
            // Focus/capture loss can end a contact before its physical release.
            // The first completion owns the cell, the later one must restore its own committed bounds.
            Assert.HasCount(2, completions);
            Assert.IsTrue(completions[0].Changed);
            Assert.IsFalse(completions[1].Changed);
            Assert.AreNotSame(completions[0].Card, completions[1].Card);
            Assert.AreEqual(sharedDestination, SavedBounds(completions[0].Card));
            Assert.AreEqual(completions[1].Card == card ? firstCommitted : new(3, 3, 1, 1), SavedBounds(completions[1].Card));
        });

    [TestMethod]
    public Task EscapeDiscardsActivePreviewAndOtherPointersCannotCompleteIt() =>
        WithEditorAsync(false, (window, grid, card) =>
        {
            var initial = SavedBounds(card);
            var start = BodyPoint(card, window);
            var end = Offset(grid, start, 1, 0);
            var moved = initial with { Column = initial.Column + 1 };
            var completed = new List<bool>();
            card.EditCompleted += (_, e) => completed.Add(e.HasChanged);

            window.MouseDown(start, MouseButton.Left);
            window.MouseMove(end, RawInputModifiers.LeftMouseButton);
            Assert.AreEqual(moved, VisualBounds(card));
            Press(window, Key.Escape, PhysicalKey.Escape);
            Assert.AreEqual(initial, VisualBounds(card), "Escape restores this gesture's starting bounds.");
            window.MouseUp(end, MouseButton.Left);
            Assert.AreEqual(initial, SavedBounds(card));
            CollectionAssert.AreEqual(new[] { false }, completed);
            Assert.IsTrue(card.IsSelected && card.IsEditing);

            window.UpdateLayout();
            using var owner = window.TouchBegin(start);
            using var other = window.TouchBegin(start + new Vector(2, 2));
            window.TouchMove(other, end);
            window.TouchEnd(other, end);
            Assert.AreEqual(initial, HomeCardBounds.From(card.Card));
            Assert.HasCount(1, completed, "Lifting a second contact must leave the first edit active.");
            window.TouchMove(owner, end);
            Assert.AreEqual(moved, VisualBounds(card));
            Assert.AreEqual(initial, SavedBounds(card));
            window.TouchEnd(owner, end);
            CollectionAssert.AreEqual(new[] { false, true }, completed);
            Assert.AreEqual(moved, SavedBounds(card));
        });

    private Task WithEditorAsync(bool dark, Action<Window, Grid, HomePageCardControl> verify) =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var app = App.AppViewModel;

            using var fixture = new OfflineSearchFixture(app.MakoClient);
            await app.MakoClient.SetTokenAsync("fixture-home-layout");
            await app.MakoClient.ValidateTokenAsync();
            fixture.RelatedResponseFactory = (_, _) => Task.FromResult("""{"illusts":[],"next_url":null}""");
            var layout = new HomePageCardLayout(HomePageCardSourceKind.WorkRelated, 1, 1) { EntryId = 910001 };
            var obstacle = new HomePageCardLayout(HomePageCardSourceKind.WorkRelated, 3, 3) { EntryId = 910002 };
            app.AppSettings.ApplicationSettings.HomePage.HomePageRows = 4;
            app.AppSettings.ApplicationSettings.HomePage.HomePageColumns = 4;
            app.HomePageCards.Clear();
            app.HomePageCards.Add(layout);
            app.HomePageCards.Add(obstacle);
            AppInfo.SaveHomePageCards(app.HomePageCards);
            var page = new HomePage();
            var host = new PageTestHost { Content = page };
            var window = new Window { Width = 1200, Height = 800, Content = host.Shell, RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light };
            try
            {
                window.Show();
                var edit = page.FindControl<CommandBarToggleButton>("EditHomeButton")!;
                var toolbar = edit.FindAncestorOfType<CommandBar>()!;
                toolbar.IsOpen = true;
                await RenderAsync(window);
                Assert.IsTrue(edit.Focus(NavigationMethod.Tab));
                Press(window, Key.Space, PhysicalKey.Space);
                toolbar.IsOpen = false;
                await RenderAsync(window);
                var grid = page.FindControl<Grid>("HomeGrid")!;
                var card = grid.Children.OfType<HomePageCardControl>().Single(control => control.Card == layout);
                Assert.IsTrue(card.IsEditing);
                verify(window, grid, card);
                foreach (var control in grid.Children.OfType<HomePageCardControl>())
                    Assert.AreEqual(SavedBounds(control), VisualBounds(control));
                Assert.AreEqual(0, host.Navigations);
                Assert.IsEmpty(fixture.UnexpectedRequests);
            }
            finally
            {
                host.Shell.ClosePage(page);
                window.Close();
            }
        });

    // The center is the quick-delete button. Use the body between that button and the edge handles.
    private static Point BodyPoint(HomePageCardControl card, Window window) =>
        card.TranslatePoint(new Point(card.Bounds.Width * 0.25, card.Bounds.Height * 0.4), window)!.Value;

    private static HomeCardBounds SavedBounds(HomePageCardControl card) =>
        HomeCardBounds.From(AppInfo.LoadHomePageCards(App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>())!
            .Single(layout => layout.EntryId == card.Card.EntryId));

    private static HomeCardBounds VisualBounds(HomePageCardControl card) =>
        new(Grid.GetColumn(card), Grid.GetRow(card), Grid.GetColumnSpan(card), Grid.GetRowSpan(card));

    private static void AssertBrush(Control control, IBrush? actual, object token)
    {
        Assert.IsTrue(control.TryFindResource(token, control.ActualThemeVariant, out var resource));
        var expected = resource is ISolidColorBrush brush ? brush.Color : (Color) resource!;
        Assert.AreEqual(expected, Assert.IsInstanceOfType<ISolidColorBrush>(actual).Color, token.ToString());
    }

    private static Point Offset(Grid grid, Point point, int columns, int rows) => point + new Vector(
        columns * (grid.Bounds.Width + grid.ColumnSpacing) / grid.ColumnDefinitions.Count,
        rows * (grid.Bounds.Height + grid.RowSpacing) / grid.RowDefinitions.Count);
}
