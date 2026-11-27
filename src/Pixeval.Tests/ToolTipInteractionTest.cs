using System;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Microsoft.VisualStudio.TestTools.UnitTesting;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class ToolTipInteractionTest
{
    [TestMethod]
    public async Task OverlayToolTipDoesNotInterceptUnderlyingClick()
    {
        await using var session = HeadlessUnitTestSession.StartNew(typeof(MaterialThemeIntegrationTest.MaterialTestApplication));
        await session.Dispatch(() =>
        {
            var button = new Button
            {
                Width = 300,
                Height = 280,
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Content = "Click target"
            };
            ToolTip.SetPlacement(button, PlacementMode.Center);
            ToolTip.SetTip(button, "Overlay tooltip content that overlaps the target button");
            var clicks = 0;
            button.Click += (_, _) => clicks++;

            var window = new Window { Width = 480, Height = 320, Content = button };
            IInputElement? releasedCapture = null;
            EventHandler<PointerReleasedEventArgs> onReleased = (_, e) => releasedCapture = e.Pointer.Captured;
            window.AddHandler(InputElement.PointerReleasedEvent, onReleased, RoutingStrategies.Tunnel | RoutingStrategies.Bubble, true);
            try
            {
                window.Show();
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);

                var buttonRect = new Rect(button.TranslatePoint(default, window)!.Value, button.Bounds.Size);
                // Move pointer over the button so ToolTipService tracks it as the active tip owner, matching real pointer interaction.
                window.MouseMove(buttonRect.Center);
                ToolTip.SetIsOpen(button, true);
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
                Dispatcher.UIThread.RunJobs();
                window.UpdateLayout();

                var host = window.GetVisualDescendants().OfType<OverlayPopupHost>().Single();
                var toolTip = host.GetVisualDescendants().OfType<ToolTip>().Single();
                var tipRect = new Rect(toolTip.TranslatePoint(default, window)!.Value, toolTip.Bounds.Size);
                var overlap = buttonRect.Intersect(tipRect);
                Assert.IsTrue(overlap.Width > 4 && overlap.Height > 4,
                    $"Expected ToolTip {tipRect} to overlap target Button {buttonRect}.");
                var point = overlap.Center;

                var hit = window.InputHitTest(point);
                Assert.IsFalse(toolTip.IsHitTestVisible, "A visible tooltip must allow pointer input to reach its target.");
                Assert.IsTrue(hit is Visual visual && (ReferenceEquals(visual, button) || button.IsVisualAncestorOf(visual)),
                    $"InputHitTest must hit Button instead of {hit}.");
                window.MouseDown(point, MouseButton.Left);
                window.MouseUp(point, MouseButton.Left);
                Dispatcher.UIThread.RunJobs();
                Assert.AreEqual(1, clicks, "Single pointer click under an overlapping overlay ToolTip must activate the Button.");
                Assert.AreNotEqual("PopupOverlayLayer", releasedCapture?.GetType().Name);
            }
            finally
            {
                window.RemoveHandler(InputElement.PointerReleasedEvent, onReleased);
                window.Close();
            }
        }, CancellationToken.None);
    }
}
