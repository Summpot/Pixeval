using System;
using System.IO;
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
using Avalonia.Markup.Xaml;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.I18N;
using Pixeval.Utilities;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class MaterialCompatibilityTest
{
    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task MixedThemeTypographyStillNeedsItsCompatibilityBoundary(bool compatibility)
    {
        await using var session = HeadlessUnitTestSession.StartNew(compatibility
            ? typeof(MaterialThemeIntegrationTest.MaterialTestApplication)
            : typeof(WithoutCompatibilityApplication));
        await session.Dispatch(() =>
        {
            var fallback = new TextBlock { FontSize = 32, Text = "字体 Font\n第二行" };
            var item = new TabStripItem { Content = "标签 Tab" };
            var tabs = new TabStrip { ItemsSource = new[] { item }, SelectedIndex = 0 };
            var window = new Window { Width = 480, Height = 320, Content = new StackPanel { Children = { fallback, tabs } } };
            try
            {
                Pixeval.Common.MaterialAnimation.Initialize(window);
                window.Show();
                foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    Application.Current!.RequestedThemeVariant = theme;
                    window.UpdateLayout();
                    Dispatcher.UIThread.RunJobs();
                    if (compatibility)
                    {
                        Assert.IsTrue(double.IsNaN(fallback.LineHeight), "Fallback text must retain automatic line height at a larger font size.");
                        Assert.IsTrue(fallback.Bounds.Height >= 64, "Two 32-DIP lines must not be compressed into the body line height.");
                        Assert.AreEqual(14d, item.FontSize);
                        Assert.AreEqual(20d, item.GetValue(TextBlock.LineHeightProperty));
                    }
                    else
                    {
                        Assert.AreEqual(24d, fallback.LineHeight, "Revisit the fallback rule if upstream stops imposing BodyLarge line height.");
                        Assert.AreEqual(24d, item.GetValue(TextBlock.LineHeightProperty), "Revisit the tab rule if upstream supplies a complete item typography.");
                    }
                }
            }
            finally
            {
                window.Close();
            }
        }, CancellationToken.None);
    }

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task OverlayToolTipDoesNotInterceptUnderlyingClick(bool compatibility)
    {
        await using var session = HeadlessUnitTestSession.StartNew(compatibility
            ? typeof(MaterialThemeIntegrationTest.MaterialTestApplication)
            : typeof(WithoutCompatibilityApplication));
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
                var hostRect = new Rect(host.TranslatePoint(default, window)!.Value, host.Bounds.Size);
                var overlap = buttonRect.Intersect(hostRect);
                Assert.IsTrue(overlap.Width > 4 && overlap.Height > 4,
                    $"Expected OverlayPopupHost {hostRect} to overlap target Button {buttonRect}.");
                var point = overlap.Center;

                var hit = window.InputHitTest(point);
                if (compatibility)
                {
                    Assert.IsFalse(toolTip.IsHitTestVisible, "Compatibility rule must mark plain ToolTip non-hit-testable.");
                    Assert.IsTrue(hit is Visual visual && (ReferenceEquals(visual, button) || button.IsVisualAncestorOf(visual)),
                        $"With compatibility rule active, InputHitTest must hit Button instead of {hit}.");
                    window.MouseDown(point, MouseButton.Left);
                    window.MouseUp(point, MouseButton.Left);
                    Dispatcher.UIThread.RunJobs();
                    Assert.AreEqual(1, clicks, "Single pointer click under an overlapping overlay ToolTip must activate the Button.");
                    Assert.AreNotEqual("PopupOverlayLayer", releasedCapture?.GetType().Name);
                }
                else
                {
                    Assert.IsTrue(toolTip.IsHitTestVisible, "Without compatibility rule, upstream ToolTip defaults to hit-testable.");
                    Assert.IsTrue(hit is Visual visual && (ReferenceEquals(visual, toolTip) || toolTip.IsVisualAncestorOf(visual)),
                        $"Without compatibility rule, InputHitTest must hit ToolTip instead of {hit}.");
                    window.MouseDown(point, MouseButton.Left);
                    window.MouseUp(point, MouseButton.Left);
                    Dispatcher.UIThread.RunJobs();
                    Assert.AreEqual(0, clicks, "Without compatibility rule, overlapping overlay ToolTip drops the click.");
                    Assert.AreEqual("PopupOverlayLayer", releasedCapture?.GetType().Name,
                        "Detaching the captured ToolTip overlay must leave PointerReleased captured by PopupOverlayLayer.");
                }
            }
            finally
            {
                window.RemoveHandler(InputElement.PointerReleasedEvent, onReleased);
                window.Close();
            }
        }, CancellationToken.None);
    }

    public sealed class WithoutCompatibilityApplication : Application
    {
        public override void Initialize()
        {
            var project = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "..", "..", "..", "Pixeval"));
            if (!I18NManager.CandidatePaths.Contains(project))
                I18NManager.CandidatePaths.Add(project);
            I18NManager.Register(new JsonMarkdownLangPlugin(), LanguageHelper.DefaultLanguage);
            var theme = (Styles) AvaloniaXamlLoader.Load(new Uri("avares://Pixeval/Themes/PixevalTheme.axaml"));
            // Compiled StyleInclude entries are embedded Styles, not runtime include objects.
            var compatibility = theme.OfType<Styles>().Single(styles => styles.OfType<Style>().Any(style =>
                style.Selector?.ToString() is { } selector && selector.Contains("ColorPicker /template/ DropDownButton", StringComparison.Ordinal)));
            _ = theme.Remove(compatibility);
            Styles.Add(theme);
        }

        public static AppBuilder BuildAvaloniaApp() => AppBuilder.Configure<WithoutCompatibilityApplication>()
            .UseSkia()
            .UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false, ShouldRenderOnUIThread = true })
            .WithPixevalFonts();
    }
}
