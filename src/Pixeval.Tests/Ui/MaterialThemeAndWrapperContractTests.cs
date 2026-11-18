// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Presenters;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ComposeAnimation;
using FluentIcons.Avalonia;
using FluentIcons.Common;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Tokens;
using Material3Expressive.Tokens;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.Utilities;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class MaterialThemeAndWrapperContractTests
{
    private const double MinWcagContrast = 4.5;
    private static readonly Color MagentaFallback = Color.FromArgb(255, 255, 0, 255);

    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task MaterialResourcesBrushesResolveAcrossLightDarkAndNestedScopes() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var rootProbe = new Border { Width = 20, Height = 20 };
            var darkScopeProbe = new Border { Width = 20, Height = 20 };
            var lightScopeProbe = new Border { Width = 20, Height = 20 };
            var nestedLightInDarkProbe = new Border { Width = 20, Height = 20 };

            var window = new Window
            {
                Width = 640,
                Height = 480,
                Content = new StackPanel
                {
                    Children =
                    {
                        rootProbe,
                        new ThemeVariantScope
                        {
                            RequestedThemeVariant = ThemeVariant.Dark,
                            Child = new StackPanel
                            {
                                Children =
                                {
                                    darkScopeProbe,
                                    new ThemeVariantScope
                                    {
                                        RequestedThemeVariant = ThemeVariant.Light,
                                        Child = nestedLightInDarkProbe
                                    }
                                }
                            }
                        },
                        new ThemeVariantScope
                        {
                            RequestedThemeVariant = ThemeVariant.Light,
                            Child = lightScopeProbe
                        }
                    }
                }
            };

            try
            {
                window.Show();

                foreach (var appTheme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    Application.Current!.RequestedThemeVariant = appTheme;
                    await RenderAsync(window);

                    AssertThemeProbe(rootProbe, appTheme);
                    AssertThemeProbe(darkScopeProbe, ThemeVariant.Dark);
                    AssertThemeProbe(lightScopeProbe, ThemeVariant.Light);
                    AssertThemeProbe(nestedLightInDarkProbe, ThemeVariant.Light);
                }

                Application.Current!.RequestedThemeVariant = ThemeVariant.Light;
                await RenderAsync(window);
                var lightSurface = EffectiveColor(FindBrush(rootProbe, "ApplicationPageBackgroundThemeBrush"));
                var lightSuccessBg = EffectiveColor(FindBrush(rootProbe, "SystemFillColorSuccessBackgroundBrush"));
                var lightCautionBg = EffectiveColor(FindBrush(rootProbe, "SystemFillColorCautionBackgroundBrush"));

                var darkSurface = EffectiveColor(FindBrush(darkScopeProbe, "ApplicationPageBackgroundThemeBrush"));
                var darkSuccessBg = EffectiveColor(FindBrush(darkScopeProbe, "SystemFillColorSuccessBackgroundBrush"));
                var darkCautionBg = EffectiveColor(FindBrush(darkScopeProbe, "SystemFillColorCautionBackgroundBrush"));

                Assert.AreNotEqual(lightSurface, darkSurface);
                Assert.AreNotEqual(lightSuccessBg, darkSuccessBg);
                Assert.AreNotEqual(lightCautionBg, darkCautionBg);
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    public Task AppFontFamilyPropagationAndAnimationScopeIsolation() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var longText = "Pixeval 主题字体与排版测试 🎨🌸✨ " + new string('あ', 48);
            var textBlock = new TextBlock
            {
                Text = longText,
                TextWrapping = TextWrapping.Wrap,
                Width = 260
            };
            var button = new Button { Content = "按钮标签 / Button 🌸" };
            var textBox = new TextBox { Text = "输入中文文本 🚀", Width = 320 };
            var editor = new TextEditor
            {
                Text = "header:\n  - page: Home\n",
                Width = 320,
                Height = 120
            };
            var popupButton = new Button { Content = "Open menu 🌸" };
            var menuFlyout = new MenuFlyout
            {
                Items =
                {
                    new MenuItem { Header = "Popup item 1" },
                    new Separator(),
                    new MenuItem { Header = "Popup item 2" }
                }
            };
            popupButton.Flyout = menuFlyout;
            ToolTip.SetTip(button, "Tooltip text 提示");

            var window = new Window
            {
                Width = 640,
                Height = 560,
                Content = new StackPanel
                {
                    Margin = new Thickness(16),
                    Spacing = 10,
                    Children = { textBlock, button, textBox, editor, popupButton }
                }
            };

            var animationFailures = new List<Exception>();
            try
            {
                window.ApplyStyling();
                var scope = AnimationScope.GetRoot(window);
                scope.AnimationFailed += (_, args) => animationFailures.Add(args.Exception);

                window.Show();
                await RenderAsync(window);

                Assert.IsTrue(MaterialAnimation.GetInitializeScope(window));
                var monospace = Assert.IsInstanceOfType<FontFamily>(window.FindResource("PixevalMonospaceFontFamily"));
                Assert.AreEqual(monospace, editor.FontFamily);
                Assert.IsTrue(double.IsNaN(textBlock.LineHeight));
                Assert.IsTrue(textBlock.Bounds.Height >= 40, $"Wrapped CJK/Emoji text collapsed to {textBlock.Bounds.Height}.");

                const string cjkFontName = "fonts:PixevalCjk#Noto Sans SC";
                App.ApplyAppFontFamily([cjkFontName]);
                await RenderAsync(window);

                var applied = Assert.IsInstanceOfType<FontFamily>(Application.Current!.Resources["ContentControlThemeFontFamily"]);
                Assert.AreEqual(applied, Application.Current.Resources[MaterialTokens.Ref.Typeface.Brand]);
                Assert.AreEqual(applied, Application.Current.Resources[MaterialTokens.Ref.Typeface.Plain]);
                Assert.AreEqual(applied, textBlock.FontFamily);
                var buttonPresenter = button.GetVisualDescendants().OfType<ContentPresenter>()
                    .Single(static presenter => presenter.Name is "PART_ContentPresenter");
                Assert.AreEqual(applied, buttonPresenter.FontFamily);
                var textPresenter = textBox.GetVisualDescendants().OfType<TextPresenter>().Single();
                Assert.AreEqual(applied, textPresenter.FontFamily);
                Assert.AreEqual(monospace, editor.FontFamily, "TextEditor must preserve PixevalMonospaceFontFamily.");

                ToolTip.SetIsOpen(button, true);
                await RenderAsync(window);
                ToolTip.SetIsOpen(button, false);
                await RenderAsync(window);

                menuFlyout.ShowAt(popupButton);
                await RenderAsync(window);
                Assert.IsTrue(menuFlyout.IsOpen);
                var flyoutPresenter = menuFlyout.Items.OfType<MenuItem>().First().FindAncestorOfType<MenuFlyoutPresenter>();
                Assert.IsNotNull(flyoutPresenter);
                var popupContentScope = AnimationScope.Get(flyoutPresenter);
                Assert.IsNotNull(popupContentScope);
                Assert.AreSame(window, TopLevel.GetTopLevel(flyoutPresenter));
                menuFlyout.Hide();
                await RenderAsync(window);

                Assert.IsEmpty(animationFailures);
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task BasicActionControlsSupportInteractiveStatesAcrossThemes(bool dark) =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            Application.Current!.RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light;
            var theme = dark ? ThemeVariant.Dark : ThemeVariant.Light;

            var buttonClicks = 0;
            var button = new Button
            {
                Content = "Primary action",
                Command = new RelayCommand(() => buttonClicks++)
            };
            var toggleButton = new ToggleButton
            {
                Content = "Pin",
                IsChecked = false
            };
            var iconClicks = 0;
            var iconButton = new IconButton
            {
                Symbol = MaterialSymbols.MaterialSymbolCodepoint.Favorite,
                Command = new RelayCommand(() => iconClicks++)
            };
            AutomationProperties.SetName(iconButton, "Favorite");
            var checkBox = new CheckBox
            {
                Content = "Auto download",
                IsChecked = false
            };
            var radioA = new RadioButton
            {
                GroupName = "Mode",
                Content = "Option A",
                IsChecked = true
            };
            var radioB = new RadioButton
            {
                GroupName = "Mode",
                Content = "Option B",
                IsChecked = false
            };
            var toggleSwitch = new ToggleSwitch
            {
                Content = "Enable cache",
                IsChecked = false
            };

            var window = new Window
            {
                Width = 600,
                Height = 640,
                RequestedThemeVariant = theme,
                Content = new StackPanel
                {
                    Margin = new Thickness(24),
                    Spacing = 12,
                    Children = { button, toggleButton, iconButton, checkBox, radioA, radioB, toggleSwitch }
                }
            };

            try
            {
                window.Show();
                await RenderAsync(window);

                // 1) Button: Normal -> PointerOver -> Pressed -> Focused -> Disabled
                await VerifyPressableStatesAsync(window, button, () => buttonClicks, expectedAfterInvoke: 1);

                // 2) ToggleButton: Normal -> PointerOver -> Pressed -> Checked -> Focused -> Disabled
                var uncheckedBg = EffectiveColor(toggleButton.Background);
                await VerifyPressableStatesAsync(window, toggleButton, () => toggleButton.IsChecked == true ? 1 : 0, expectedAfterInvoke: 1);
                var checkedBg = EffectiveColor(toggleButton.Background);
                Assert.AreNotEqual(uncheckedBg, checkedBg, $"ToggleButton checked color must differ from unchecked ({theme.Key}).");
                Assert.IsTrue(Contrast(toggleButton.Foreground, toggleButton.Background) >= MinWcagContrast);
                await AssertDisabledBlocksInputAsync(window, toggleButton, () =>
                {
                    PressKey(window, Key.Space, PhysicalKey.Space, " ");
                    return toggleButton.IsChecked == true;
                }, expectedValue: true);

                // 3) m3:IconButton: Normal -> PointerOver -> Pressed -> Focused -> Disabled
                await VerifyPressableStatesAsync(window, iconButton, () => iconClicks, expectedAfterInvoke: 1);

                // 4) CheckBox: Normal -> PointerOver -> Pressed -> Checked -> Focused -> Disabled
                await VerifyToggleControlStatesAsync(window, checkBox, () => checkBox.IsChecked == true);

                // 5) RadioButton: Normal -> PointerOver -> Pressed -> Checked (mutual exclusion) -> Focused -> Disabled
                var radioCenter = CenterInWindow(radioB, window);
                window.MouseMove(radioCenter);
                await RenderAsync(window);
                Assert.IsTrue(radioB.IsPointerOver);
                window.MouseDown(radioCenter, MouseButton.Left);
                await RenderAsync(window);
                Assert.IsTrue(radioB.IsPressed);
                window.MouseUp(radioCenter, MouseButton.Left);
                await RenderAsync(window);
                Assert.IsTrue(radioB.IsChecked == true);
                Assert.IsTrue(radioA.IsChecked == false);
                window.FocusManager?.Focus(null);
                Assert.IsTrue(radioB.Focus(NavigationMethod.Tab));
                await RenderAsync(window);
                Assert.IsTrue(radioB.Classes.Contains(":focus-visible"));
                await AssertDisabledBlocksInputAsync(window, radioA, () =>
                {
                    PressKey(window, Key.Space, PhysicalKey.Space, " ");
                    return radioA.IsChecked == true;
                }, expectedValue: false);

                // 6) ToggleSwitch: Normal -> PointerOver -> Pressed -> Checked -> Focused -> Disabled
                await VerifyToggleControlStatesAsync(window, toggleSwitch, () => toggleSwitch.IsChecked == true);
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task MenusContextMenusAndSeparatorsPreserveCommandsShortcutsEscapeAndFocus(bool dark) =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            Application.Current!.RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light;
            var theme = dark ? ThemeVariant.Dark : ThemeVariant.Light;

            var executedWith = new List<string?>();
            var canExecute = false;
            var enabledCommand = new RelayCommand<string>(param => executedWith.Add(param));
            var gatedCommand = new RelayCommand<string>(param => executedWith.Add(param), _ => canExecute);
            var toggleCommand = new RelayCommand<string>(param => executedWith.Add(param));

            var copyGesture = new KeyGesture(Key.K, KeyModifiers.Control);
            var flyoutAnchor = new Button { Content = "Flyout anchor" };
            var flyoutEnabled = new MenuItem
            {
                Header = "Run action",
                Command = enabledCommand,
                CommandParameter = "flyout-param",
                InputGesture = copyGesture
            };
            var flyoutGated = new MenuItem
            {
                Header = "Gated action",
                Command = gatedCommand,
                CommandParameter = "gated-param"
            };
            var flyoutSeparator = new Separator();
            var flyout = new MenuFlyout
            {
                Items = { flyoutEnabled, flyoutSeparator, flyoutGated }
            };
            flyoutAnchor.Flyout = flyout;
            flyoutAnchor.KeyBindings.Add(new KeyBinding
            {
                Gesture = copyGesture,
                Command = enabledCommand,
                CommandParameter = "shortcut-param"
            });

            var contextAnchor = new Button { Content = "Context anchor" };
            var contextToggle = new MenuItem
            {
                Header = "Toggle option",
                ToggleType = MenuItemToggleType.CheckBox,
                IsChecked = false,
                Command = toggleCommand,
                CommandParameter = "context-toggle"
            };
            var contextDisabled = new MenuItem
            {
                Header = "Disabled context item",
                Command = gatedCommand,
                CommandParameter = "context-disabled"
            };
            var contextSeparator = new Separator();
            var contextMenu = new ContextMenu
            {
                Items = { contextToggle, contextSeparator, contextDisabled }
            };
            contextAnchor.ContextMenu = contextMenu;

            var window = new Window
            {
                Width = 640,
                Height = 480,
                RequestedThemeVariant = theme,
                Content = new StackPanel
                {
                    Margin = new Thickness(24),
                    Spacing = 16,
                    Children = { flyoutAnchor, contextAnchor }
                }
            };

            try
            {
                window.Show();
                await RenderAsync(window);

                // Shortcut gesture execution on focused anchor
                Assert.IsTrue(flyoutAnchor.Focus(NavigationMethod.Tab));
                await RenderAsync(window);
                window.KeyPress(Key.K, RawInputModifiers.Control, PhysicalKey.K, null);
                window.KeyRelease(Key.K, RawInputModifiers.Control, PhysicalKey.K, null);
                await RenderAsync(window);
                CollectionAssert.AreEqual(new[] { "shortcut-param" }, executedWith);

                // Open MenuFlyout -> check Separator, CanExecute=false, Escape dismissal & focus restoration
                ClickControl(window, flyoutAnchor);
                await RenderAsync(window);
                Assert.IsTrue(flyout.IsOpen);
                var menuPresenter = flyoutEnabled.FindAncestorOfType<MenuFlyoutPresenter>()!;
                Assert.IsTrue(Contrast(flyoutEnabled.Foreground, menuPresenter.Background) >= MinWcagContrast,
                    $"MenuItem contrast failed in {theme.Key}.");
                Assert.IsTrue(flyoutSeparator.Bounds.Height > 0);
                Assert.IsFalse(flyoutGated.IsEffectivelyEnabled);
                ClickControl(window, flyoutGated);
                await RenderAsync(window);
                CollectionAssert.AreEqual(new[] { "shortcut-param" }, executedWith, "Disabled menu item must not execute.");
                Assert.IsTrue(flyout.IsOpen);

                PressKey(window, Key.Escape, PhysicalKey.Escape, null);
                await RenderAsync(window);
                Assert.IsFalse(flyout.IsOpen);
                Assert.AreSame(flyoutAnchor, window.FocusManager.GetFocusedElement());

                // Reopen MenuFlyout -> click enabled item with CommandParameter
                ClickControl(window, flyoutAnchor);
                await RenderAsync(window);
                Assert.IsTrue(flyout.IsOpen);
                ClickControl(window, flyoutEnabled);
                await RenderAsync(window);
                Assert.IsFalse(flyout.IsOpen);
                CollectionAssert.AreEqual(new[] { "shortcut-param", "flyout-param" }, executedWith);

                // Open MenuFlyout and toggle CanExecute dynamically while open
                ClickControl(window, flyoutAnchor);
                await RenderAsync(window);
                Assert.IsTrue(flyout.IsOpen);
                canExecute = true;
                gatedCommand.NotifyCanExecuteChanged();
                await RenderAsync(window);
                Assert.IsTrue(flyoutGated.IsEffectivelyEnabled);
                canExecute = false;
                gatedCommand.NotifyCanExecuteChanged();
                await RenderAsync(window);
                Assert.IsFalse(flyoutGated.IsEffectivelyEnabled);
                PressKey(window, Key.Escape, PhysicalKey.Escape, null);
                await RenderAsync(window);
                Assert.IsFalse(flyout.IsOpen);

                // ContextMenu via right-click -> Escape dismissal & focus restoration
                Assert.IsTrue(contextAnchor.Focus(NavigationMethod.Tab));
                await RenderAsync(window);
                RightClickControl(window, contextAnchor);
                await RenderAsync(window);
                Assert.IsTrue(contextMenu.IsOpen);
                Assert.IsTrue(contextSeparator.Bounds.Height > 0);
                Assert.IsFalse(contextDisabled.IsEffectivelyEnabled);

                PressKey(window, Key.Escape, PhysicalKey.Escape, null);
                await RenderAsync(window);
                Assert.IsFalse(contextMenu.IsOpen);
                Assert.AreSame(contextAnchor, window.FocusManager.GetFocusedElement());

                // Reopen ContextMenu -> click toggle item
                RightClickControl(window, contextAnchor);
                await RenderAsync(window);
                Assert.IsTrue(contextMenu.IsOpen);
                ClickControl(window, contextToggle);
                await RenderAsync(window);
                Assert.IsFalse(contextMenu.IsOpen);
                Assert.IsTrue(contextToggle.IsChecked);
                CollectionAssert.AreEqual(new[] { "shortcut-param", "flyout-param", "context-toggle" }, executedWith);
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    public async Task PixevalBadgeEnforcesContrastAccessibilityAndDynamicCultureSwitching()
    {
        await UiTestSession.RunAsync(TestContext, async _ =>
        {
            Assert.AreEqual("zh-Hans", CultureInfo.CurrentUICulture.Name);
            await AssertBadgesAcrossThemesAsync(expectedFollowing: "关注中");
        }, culture: "zh-Hans");

        await UiTestSession.RunAsync(TestContext, async _ =>
        {
            Assert.AreEqual("en-US", CultureInfo.CurrentUICulture.Name);
            await AssertBadgesAcrossThemesAsync(expectedFollowing: "Following");
        }, culture: "en-US");
    }

    [TestMethod]
    public Task InfoBarModesPreserveContrastAndDistinctIconsAcrossScopes() =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            var modes = Enum.GetValues<InfoBarMode>();
            var rootBars = modes.Select(mode => new InfoBar
            {
                Mode = mode,
                Text = $"Message for {mode} with wrapping text"
            }).ToArray();
            var scopedDarkBars = modes.Select(mode => new InfoBar
            {
                Mode = mode,
                Text = $"Dark scoped {mode}"
            }).ToArray();
            var scopedLightBars = modes.Select(mode => new InfoBar
            {
                Mode = mode,
                Text = $"Light scoped {mode}"
            }).ToArray();
            var dynamicBar = new InfoBar
            {
                Mode = InfoBarMode.Info,
                Text = "Dynamic mode bar"
            };

            var rootPanel = new StackPanel { Spacing = 8 };
            foreach (var bar in rootBars)
                rootPanel.Children.Add(bar);
            rootPanel.Children.Add(dynamicBar);

            var darkPanel = new StackPanel { Spacing = 8 };
            foreach (var bar in scopedDarkBars)
                darkPanel.Children.Add(bar);

            var lightPanel = new StackPanel { Spacing = 8 };
            foreach (var bar in scopedLightBars)
                lightPanel.Children.Add(bar);

            var window = new Window
            {
                Width = 420,
                Height = 960,
                Content = new StackPanel
                {
                    Margin = new Thickness(16),
                    Spacing = 12,
                    Children =
                    {
                        rootPanel,
                        new ThemeVariantScope { RequestedThemeVariant = ThemeVariant.Dark, Child = darkPanel },
                        new ThemeVariantScope { RequestedThemeVariant = ThemeVariant.Light, Child = lightPanel }
                    }
                }
            };

            try
            {
                window.Show();
                foreach (var appTheme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                {
                    Application.Current!.RequestedThemeVariant = appTheme;
                    await RenderAsync(window);

                    AssertInfoBars(rootBars, $"root-{appTheme.Key}");
                    AssertInfoBars(scopedDarkBars, $"nested-dark-in-{appTheme.Key}");
                    AssertInfoBars(scopedLightBars, $"nested-light-in-{appTheme.Key}");

                    foreach (var mode in modes)
                    {
                        dynamicBar.Mode = mode;
                        await RenderAsync(window);
                        var surface = dynamicBar.GetVisualDescendants().OfType<MaterialSurface>().Single();
                        Assert.IsTrue(Contrast(dynamicBar.Foreground, surface.Background) >= MinWcagContrast,
                            $"Dynamic InfoBar {mode} in {appTheme.Key} failed contrast.");
                    }
                }
            }
            finally
            {
                window.Close();
            }
        });

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public Task HeartButtonIconTextAndDigitalSignalItemMaintainContracts(bool dark) =>
        UiTestSession.RunAsync(TestContext, async _ =>
        {
            Application.Current!.RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light;
            var theme = dark ? ThemeVariant.Dark : ThemeVariant.Light;

            var model = new HeartItemModel { State = HeartButtonState.Unchecked };
            var heart = new HeartButton
            {
                Width = 40,
                Height = 40,
                DataContext = model,
                [!HeartButton.StateProperty] = new Avalonia.Data.Binding(nameof(HeartItemModel.State))
            };
            var iconText = new IconText
            {
                Width = 120,
                HorizontalAlignment = HorizontalAlignment.Left,
                Symbol = Symbol.ImageMultiple,
                Text = "128 illustrations with very long ellipsis label"
            };
            var digitalSignal = new DigitalSignalItem
            {
                Text = "Online / 正常"
            };

            var container = new StackPanel
            {
                Margin = new Thickness(24),
                Spacing = 16,
                Children = { heart, iconText, digitalSignal }
            };
            var window = new Window
            {
                Width = 480,
                Height = 360,
                RequestedThemeVariant = theme,
                Content = container
            };

            try
            {
                window.Show();
                await RenderAsync(window);

                iconText.Foreground = FindBrush(iconText, "TextFillColorPrimaryBrush");
                digitalSignal.Fill = FindBrush(digitalSignal, "SystemFillColorSuccessBrush");
                await RenderAsync(window);

                // IconText checks
                var iconGlyph = iconText.GetVisualDescendants().OfType<SymbolIcon>().Single();
                var iconLabel = iconText.GetVisualDescendants().OfType<TextBlock>().Single();
                Assert.AreEqual(Symbol.ImageMultiple, iconGlyph.Symbol);
                Assert.IsTrue(iconLabel.Bounds.Width <= iconText.Bounds.Width - iconText.IconSize);
                Assert.IsTrue(Contrast(iconLabel.Foreground, FindBrush(iconText, "ApplicationPageBackgroundThemeBrush")) >= MinWcagContrast);

                // DigitalSignalItem checks
                var signalDot = digitalSignal.GetVisualDescendants().OfType<Avalonia.Controls.Shapes.Ellipse>().Single();
                var signalText = digitalSignal.GetVisualDescendants().OfType<TextBlock>().Single();
                Assert.AreEqual(EffectiveColor(digitalSignal.Fill), EffectiveColor(signalDot.Fill));
                Assert.AreEqual("Online / 正常", signalText.Text);
                Assert.IsTrue(Contrast(signalText.Foreground, FindBrush(digitalSignal, "ApplicationPageBackgroundThemeBrush")) >= MinWcagContrast);

                // HeartButton / WaveProgressHeart checks
                var hearts = heart.GetVisualDescendants().OfType<WaveProgressHeart>().ToArray();
                Assert.HasCount(2, hearts);
                var backHeart = hearts[0];
                var frontHeart = hearts[1];
                var frontClip = frontHeart.GetVisualDescendants().OfType<Border>()
                    .Single(static border => border.Name is "PART_BorderClip");
                var frontPath = frontHeart.GetVisualDescendants().OfType<Avalonia.Controls.Shapes.Path>()
                    .Single(static path => path.Name is "PART_Heart");

                // Unchecked state
                Assert.AreEqual(0d, frontHeart.Value, 0.001);
                Assert.IsTrue(frontHeart.Classes.Contains(":empty"));
                Assert.IsFalse(frontHeart.IsWaveVisible);
                Assert.IsFalse(frontClip.IsVisible);

                // Hover preview on Unchecked -> Back.Value animates to 1, exit -> animates back to 0
                var heartCenter = CenterInWindow(heart, window);
                window.MouseMove(heartCenter);
                await UntilRenderedAsync(window, () => Math.Abs(backHeart.Value - 1d) < 0.001);
                Assert.AreEqual(1d, backHeart.Value, 0.001);
                window.MouseMove(new Point(2, 2));
                await UntilRenderedAsync(window, () => backHeart.Value < 0.001);
                Assert.AreEqual(0d, backHeart.Value, 0.001);

                // Pending state -> Value == 0.5, IsWaveVisible == true, clip visible
                model.State = HeartButtonState.Pending;
                await UntilRenderedAsync(window, () => Math.Abs(frontHeart.Value - 0.5d) < 0.001);
                Assert.AreEqual(0.5d, frontHeart.Value, 0.001);
                Assert.IsTrue(frontHeart.IsWaveVisible);
                Assert.IsFalse(frontHeart.Classes.Contains(":empty"));
                Assert.IsFalse(frontHeart.Classes.Contains(":full"));
                Assert.IsTrue(frontClip.IsVisible);

                // Checked state -> Value == 1, :full, Fill applied, hover preview stays 0
                model.State = HeartButtonState.Checked;
                await UntilRenderedAsync(window, () => Math.Abs(frontHeart.Value - 1d) < 0.001);
                Assert.AreEqual(1d, frontHeart.Value, 0.001);
                Assert.IsTrue(frontHeart.Classes.Contains(":full"));
                Assert.IsFalse(frontHeart.IsWaveVisible);
                Assert.IsFalse(frontClip.IsVisible);
                Assert.AreNotEqual(Colors.Transparent, EffectiveColor(frontPath.Fill));

                window.MouseMove(heartCenter);
                await RenderAsync(window);
                Assert.AreEqual(0d, backHeart.Value, 0.001);

                // Recycled DataContext SnapToValue: switch to a new Unchecked model snaps immediately without delay
                var recycled = new HeartItemModel { State = HeartButtonState.Unchecked };
                heart.DataContext = recycled;
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                Assert.AreEqual(0d, backHeart.Value, 0.001);
                Assert.AreEqual(0d, frontHeart.Value, 0.001);
                Assert.IsTrue(frontHeart.Classes.Contains(":empty"));
                Assert.IsFalse(frontHeart.IsWaveVisible);

                // Unload stops wave animation cleanly
                recycled.State = HeartButtonState.Pending;
                await UntilRenderedAsync(window, () => Math.Abs(frontHeart.Value - 0.5d) < 0.001);
                Assert.IsTrue(frontHeart.IsWaveVisible);
                Assert.IsNotNull(frontHeart.Transitions);
                container.Children.Remove(heart);
                await RenderAsync(window);
                Assert.IsNull(frontHeart.Transitions);
            }
            finally
            {
                window.Close();
            }
        });

    private static async Task AssertBadgesAcrossThemesAsync(string expectedFollowing)
    {
        var modes = Enum.GetValues<BadgeMode>();
        var lightBadges = modes.Select(mode => new PixevalBadge { Mode = mode }).ToArray();
        var darkBadges = modes.Select(mode => new PixevalBadge { Mode = mode }).ToArray();
        var smallBadge = new PixevalBadge { Mode = BadgeMode.R18, UseSmall = true };

        var lightPanel = new StackPanel { Spacing = 6 };
        foreach (var badge in lightBadges)
            lightPanel.Children.Add(badge);
        lightPanel.Children.Add(smallBadge);

        var darkPanel = new StackPanel { Spacing = 6 };
        foreach (var badge in darkBadges)
            darkPanel.Children.Add(badge);

        var window = new Window
        {
            Width = 480,
            Height = 720,
            Content = new StackPanel
            {
                Margin = new Thickness(16),
                Spacing = 12,
                Children =
                {
                    new ThemeVariantScope { RequestedThemeVariant = ThemeVariant.Light, Child = lightPanel },
                    new ThemeVariantScope { RequestedThemeVariant = ThemeVariant.Dark, Child = darkPanel }
                }
            }
        };

        try
        {
            window.Show();
            await RenderAsync(window);

            AssertBadgeGroup(lightBadges, expectedFollowing, "Light");
            AssertBadgeGroup(darkBadges, expectedFollowing, "Dark");

            var smallText = smallBadge.GetVisualDescendants().OfType<TextBlock>().Single();
            Assert.AreEqual(7d, smallText.FontSize);
            Assert.IsTrue(double.IsNaN(smallText.LineHeight));

            // Switch outer application theme as well and verify colors remain high-contrast
            Application.Current!.RequestedThemeVariant = ThemeVariant.Dark;
            await RenderAsync(window);
            AssertBadgeGroup(lightBadges, expectedFollowing, "Light-under-Dark");
            AssertBadgeGroup(darkBadges, expectedFollowing, "Dark-under-Dark");
        }
        finally
        {
            window.Close();
        }
    }

    private static void AssertBadgeGroup(IReadOnlyList<PixevalBadge> badges, string expectedFollowing, string label)
    {
        var visibleBgColors = new HashSet<Color>();
        foreach (var badge in badges)
        {
            if (badge.Mode is BadgeMode.None)
            {
                Assert.IsFalse(badge.IsVisible, $"BadgeMode.None must stay hidden in {label}.");
                continue;
            }

            Assert.IsTrue(badge.IsVisible, $"BadgeMode.{badge.Mode} must be visible in {label}.");
            if (badge.Mode is BadgeMode.Following)
                Assert.AreEqual(expectedFollowing, badge.Text, $"BadgeMode.Following text mismatch in {label}.");

            Assert.AreEqual(badge.Text, AutomationProperties.GetName(badge),
                $"AutomationProperties.Name must mirror Text for {badge.Mode} in {label}.");
            Assert.IsFalse(string.IsNullOrWhiteSpace(badge.Text));

            var textBlock = badge.GetVisualDescendants().OfType<TextBlock>().Single();
            Assert.IsTrue(double.IsNaN(textBlock.LineHeight), $"Badge LineHeight must remain NaN for {badge.Mode}.");

            var contrast = Contrast(badge.Foreground, badge.Background);
            Assert.IsTrue(contrast >= MinWcagContrast,
                $"BadgeMode.{badge.Mode} in {label} failed WCAG contrast: {contrast:F2}.");

            _ = visibleBgColors.Add(EffectiveColor(badge.Background));
        }

        Assert.IsTrue(visibleBgColors.Count >= 5, $"Badges must retain distinct semantic hues in {label}.");
    }

    private static void AssertInfoBars(IReadOnlyList<InfoBar> bars, string label)
    {
        var symbols = new HashSet<Symbol>();
        foreach (var bar in bars)
        {
            var icon = bar.GetVisualDescendants().OfType<SymbolIcon>().Single();
            var text = bar.GetVisualDescendants().OfType<TextBlock>().Single();
            var surface = bar.GetVisualDescendants().OfType<MaterialSurface>().Single();

            Assert.IsTrue(bar.Bounds.Width > 0 && bar.Bounds.Height > 0, $"InfoBar {bar.Mode} ({label}) has empty bounds.");
            Assert.IsTrue(text.Bounds.Height > 0);
            _ = symbols.Add(icon.Symbol);

            var contrast = Contrast(bar.Foreground, surface.Background);
            Assert.IsTrue(contrast >= MinWcagContrast,
                $"InfoBar {bar.Mode} ({label}) contrast was {contrast:F2} (< {MinWcagContrast}).");
        }

        Assert.AreEqual(bars.Count, symbols.Count, $"All InfoBarModes must have distinct symbols in {label}.");
    }

    private static void AssertThemeProbe(Control probe, ThemeVariant expectedTheme)
    {
        Assert.AreEqual(expectedTheme, probe.ActualThemeVariant);

        var expectedSurface = TokenColor(probe, MaterialTokens.Sys.Color.Surface);
        var expectedOnSurface = TokenColor(probe, MaterialTokens.Sys.Color.OnSurface);
        var expectedOnSurfaceVariant = TokenColor(probe, MaterialTokens.Sys.Color.OnSurfaceVariant);
        var expectedPrimary = TokenColor(probe, MaterialTokens.Sys.Color.Primary);
        var expectedOnPrimary = TokenColor(probe, MaterialTokens.Sys.Color.OnPrimary);
        var expectedOutline = TokenColor(probe, MaterialTokens.Sys.Color.Outline);
        var expectedOutlineVariant = TokenColor(probe, MaterialTokens.Sys.Color.OutlineVariant);
        var expectedScrim = TokenColor(probe, MaterialTokens.Sys.Color.Scrim);
        var expectedContainer = TokenColor(probe, MaterialTokens.Sys.Color.SurfaceContainer);
        var expectedContainerLow = TokenColor(probe, MaterialTokens.Sys.Color.SurfaceContainerLow);
        var expectedContainerHigh = TokenColor(probe, MaterialTokens.Sys.Color.SurfaceContainerHigh);
        var expectedContainerHighest = TokenColor(probe, MaterialTokens.Sys.Color.SurfaceContainerHighest);
        var expectedSecondaryContainer = TokenColor(probe, MaterialTokens.Sys.Color.SecondaryContainer);
        var expectedError = TokenColor(probe, MaterialTokens.Sys.Color.Error);
        var expectedErrorContainer = TokenColor(probe, MaterialTokens.Sys.Color.ErrorContainer);

        AssertBrushColor(probe, "ApplicationPageBackgroundThemeBrush", expectedSurface);
        AssertBrushColor(probe, "SolidBackgroundFillColorBaseBrush", expectedSurface);
        AssertBrushColor(probe, "LayerFillColorAltBrush", expectedSurface);

        AssertBrushColor(probe, "SmokeFillColorDefaultBrush", expectedScrim, expectedOpacity: 0.32);
        var expectedTranslucentOpacity = expectedTheme == ThemeVariant.Dark ? 0.56 : 0.64;
        AssertBrushColor(probe, "PixevalTranslucentBackground", expectedSurface, expectedOpacity: expectedTranslucentOpacity);

        AssertBrushColor(probe, "SurfaceStrokeColorDefaultBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "SurfaceStrokeColorFlyoutBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "ControlStrokeColorDefaultBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "DividerStrokeColorDefaultBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "CardStrokeColorDefaultBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "SystemControlForegroundBaseLowBrush", expectedOutlineVariant);
        AssertBrushColor(probe, "ControlStrongStrokeColorDefaultBrush", expectedOutline);

        AssertBrushColor(probe, "FocusStrokeColorOuterBrush", expectedPrimary);
        AssertBrushColor(probe, "FocusStrokeColorInnerBrush", expectedOnPrimary);
        AssertBrushColor(probe, "AccentTextFillColorPrimaryBrush", expectedPrimary);
        AssertBrushColor(probe, "AccentFillColorDefaultBrush", expectedPrimary);
        AssertBrushColor(probe, "TextOnAccentFillColorPrimaryBrush", expectedOnPrimary);

        AssertBrushColor(probe, "TextFillColorPrimaryBrush", expectedOnSurface);
        AssertBrushColor(probe, "TextFillColorSecondaryBrush", expectedOnSurfaceVariant);
        AssertBrushColor(probe, "SystemControlForegroundBaseMediumBrush", expectedOnSurfaceVariant);
        AssertBrushColor(probe, "TextFillColorTertiaryBrush", expectedOnSurface, expectedOpacity: 0.6);
        AssertBrushColor(probe, "TextFillColorDisabledBrush", expectedOnSurface, expectedOpacity: 0.38);

        AssertBrushColor(probe, "ControlFillColorDefaultBrush", expectedContainer);
        AssertBrushColor(probe, "ControlFillColorSecondaryBrush", expectedContainerHigh);
        AssertBrushColor(probe, "ControlFillColorTertiaryBrush", expectedContainerHighest);
        AssertBrushColor(probe, "ControlSolidFillColorDefaultBrush", expectedContainer);
        AssertBrushColor(probe, "CardBackgroundFillColorDefaultBrush", expectedContainerLow);
        AssertBrushColor(probe, "CardBackgroundFillColorSecondaryBrush", expectedContainer);
        AssertBrushColor(probe, "SolidBackgroundFillColorSecondaryBrush", expectedContainerLow);
        AssertBrushColor(probe, "SolidBackgroundFillColorTertiaryBrush", expectedContainer);
        AssertBrushColor(probe, "SolidBackgroundFillColorQuarternaryBrush", expectedContainerHigh);
        AssertBrushColor(probe, "LayerFillColorDefaultBrush", expectedContainerLow);

        AssertBrushColor(probe, "SystemFillColorAttentionBrush", expectedPrimary);
        AssertBrushColor(probe, "SystemFillColorAttentionBackgroundBrush", expectedSecondaryContainer);
        AssertBrushColor(probe, "SystemFillColorCriticalBrush", expectedError);
        AssertBrushColor(probe, "SystemFillColorCriticalBackgroundBrush", expectedErrorContainer);

        var textPrimary = FindBrush(probe, "TextFillColorPrimaryBrush");
        var surface = FindBrush(probe, "ApplicationPageBackgroundThemeBrush");
        var successFg = FindBrush(probe, "SystemFillColorSuccessBrush");
        var successBg = FindBrush(probe, "SystemFillColorSuccessBackgroundBrush");
        var cautionFg = FindBrush(probe, "SystemFillColorCautionBrush");
        var cautionBg = FindBrush(probe, "SystemFillColorCautionBackgroundBrush");

        Assert.IsTrue(Contrast(textPrimary, successBg) >= MinWcagContrast,
            $"OnSurface vs SuccessBackground failed contrast in {expectedTheme.Key}.");
        Assert.IsTrue(Contrast(textPrimary, cautionBg) >= MinWcagContrast,
            $"OnSurface vs CautionBackground failed contrast in {expectedTheme.Key}.");
        Assert.IsTrue(Contrast(successFg, successBg) >= MinWcagContrast,
            $"SuccessBrush vs SuccessBackground failed contrast in {expectedTheme.Key}.");
        Assert.IsTrue(Contrast(cautionFg, cautionBg) >= MinWcagContrast,
            $"CautionBrush vs CautionBackground failed contrast in {expectedTheme.Key}.");
        Assert.IsTrue(Contrast(successFg, surface) >= MinWcagContrast,
            $"SuccessBrush vs Surface failed contrast in {expectedTheme.Key}.");
        Assert.IsTrue(Contrast(cautionFg, surface) >= MinWcagContrast,
            $"CautionBrush vs Surface failed contrast in {expectedTheme.Key}.");
    }

    private static async Task VerifyPressableStatesAsync(
        Window window,
        Button control,
        Func<int> readCount,
        int expectedAfterInvoke)
    {
        Assert.IsNotNull(control.Template);
        Assert.IsTrue(control.Bounds.Width > 0 && control.Bounds.Height > 0);
        Assert.IsTrue(control.GetVisualDescendants().OfType<MaterialSurface>().Any());

        var normalPixels = CaptureControlPixels(window, control);
        var center = CenterInWindow(control, window);
        window.MouseMove(center);
        await RenderAsync(window);
        Assert.IsTrue(control.IsPointerOver);
        Assert.IsTrue(control.Classes.Contains(":pointerover"));

        window.MouseDown(center, MouseButton.Left);
        await RenderAsync(window);
        Assert.IsTrue(control.IsPressed);
        Assert.IsTrue(control.Classes.Contains(":pressed"));

        window.MouseUp(center, MouseButton.Left);
        await RenderAsync(window);
        Assert.AreEqual(expectedAfterInvoke, readCount());

        window.FocusManager?.Focus(null);
        Assert.IsTrue(control.Focus(NavigationMethod.Tab));
        await RenderAsync(window);
        Assert.IsTrue(control.IsFocused);
        Assert.IsTrue(control.Classes.Contains(":focus-visible"));
        var focusedPixels = CaptureControlPixels(window, control);
        Assert.IsFalse(normalPixels.SequenceEqual(focusedPixels),
            $"{control.GetType().Name} focus ring must visibly change rendered pixels.");

        if (control is not ToggleButton)
        {
            await AssertDisabledBlocksInputAsync(window, control, () =>
            {
                ClickControl(window, control);
                return readCount();
            }, expectedAfterInvoke);
        }
    }

    private static async Task VerifyToggleControlStatesAsync(
        Window window,
        ToggleButton control,
        Func<bool> isChecked)
    {
        Assert.IsNotNull(control.Template);
        Assert.IsTrue(control.Bounds.Width > 0 && control.Bounds.Height > 0);
        var uncheckedPixels = CaptureControlPixels(window, control);

        var center = CenterInWindow(control, window);
        window.MouseMove(center);
        await RenderAsync(window);
        Assert.IsTrue(control.IsPointerOver);

        window.MouseDown(center, MouseButton.Left);
        await RenderAsync(window);
        if (control is not ToggleSwitch)
            Assert.IsTrue(control.IsPressed);

        window.MouseUp(center, MouseButton.Left);
        await RenderAsync(window);
        Assert.IsTrue(isChecked(), $"{control.GetType().Name} must check on click.");
        var checkedPixels = CaptureControlPixels(window, control);
        Assert.IsFalse(uncheckedPixels.SequenceEqual(checkedPixels),
            $"{control.GetType().Name} checked state must differ visually.");

        window.FocusManager?.Focus(null);
        Assert.IsTrue(control.Focus(NavigationMethod.Tab));
        await RenderAsync(window);
        Assert.IsTrue(control.IsFocused);
        Assert.IsTrue(control.Classes.Contains(":focus-visible"));

        await AssertDisabledBlocksInputAsync(window, control, () =>
        {
            PressKey(window, Key.Space, PhysicalKey.Space, " ");
            return isChecked();
        }, expectedValue: true);
    }

    private static async Task AssertDisabledBlocksInputAsync<T>(
        Window window,
        Control control,
        Func<T> actAndRead,
        T expectedValue)
    {
        var enabledPixels = CaptureControlPixels(window, control);
        control.IsEnabled = false;
        await RenderAsync(window);
        Assert.IsFalse(control.IsEffectivelyEnabled);
        Assert.IsTrue(control.Classes.Contains(":disabled"));
        var disabledPixels = CaptureControlPixels(window, control);
        Assert.IsFalse(enabledPixels.SequenceEqual(disabledPixels),
            $"{control.GetType().Name} disabled state must change appearance.");
        Assert.AreEqual(expectedValue, actAndRead(),
            $"Disabled {control.GetType().Name} must ignore activation.");
    }

    private static void AssertBrushColor(Control scope, string key, Color expectedRgb, double expectedOpacity = 1d)
    {
        var brush = FindBrush(scope, key);
        var solid = Assert.IsInstanceOfType<ISolidColorBrush>(brush);
        Assert.AreNotEqual(MagentaFallback, solid.Color, $"{key} fell back to magenta.");
        Assert.AreEqual(expectedRgb, solid.Color, $"{key} color mismatch.");
        Assert.AreEqual(expectedOpacity, solid.Opacity, 0.001, $"{key} opacity mismatch.");
    }

    private static IBrush FindBrush(Control scope, string key)
    {
        Assert.IsTrue(scope.TryFindResource(key, scope.ActualThemeVariant, out var resource),
            $"Resource {key} was not found in {scope.ActualThemeVariant.Key}.");
        return Assert.IsInstanceOfType<IBrush>(resource);
    }

    private static Color TokenColor(Control scope, MaterialTokenKey<Color> key)
    {
        Assert.IsTrue(scope.TryFindResource(key, scope.ActualThemeVariant, out var resource),
            $"Material token {key} was not found.");
        return Assert.IsInstanceOfType<Color>(resource);
    }

    private static Color EffectiveColor(IBrush? brush)
    {
        var solid = Assert.IsInstanceOfType<ISolidColorBrush>(brush);
        var a = (byte) Math.Clamp((int) Math.Round(solid.Color.A * solid.Opacity), 0, 255);
        return Color.FromArgb(a, solid.Color.R, solid.Color.G, solid.Color.B);
    }

    private static double Contrast(IBrush? foreground, IBrush? background)
    {
        var bg = CompositeOver(EffectiveColor(background), Colors.White);
        var fg = CompositeOver(EffectiveColor(foreground), bg);
        var l1 = RelativeLuminance(fg);
        var l2 = RelativeLuminance(bg);
        return (Math.Max(l1, l2) + 0.05) / (Math.Min(l1, l2) + 0.05);
    }

    private static Color CompositeOver(Color foreground, Color background)
    {
        if (foreground.A is byte.MaxValue)
            return foreground;

        var alpha = foreground.A / 255d;
        var inverse = 1d - alpha;
        return Color.FromRgb(
            (byte) Math.Round(foreground.R * alpha + background.R * inverse),
            (byte) Math.Round(foreground.G * alpha + background.G * inverse),
            (byte) Math.Round(foreground.B * alpha + background.B * inverse));
    }

    private static double RelativeLuminance(Color color)
    {
        static double Channel(byte value)
        {
            var srgb = value / 255d;
            return srgb <= 0.03928 ? srgb / 12.92 : Math.Pow((srgb + 0.055) / 1.055, 2.4);
        }

        return 0.2126 * Channel(color.R) + 0.7152 * Channel(color.G) + 0.0722 * Channel(color.B);
    }

    private static Point CenterInWindow(Control control, Visual window) =>
        new Rect(
            control.TranslatePoint(default, window) ?? throw new AssertFailedException($"{control} is detached."),
            control.Bounds.Size).Center;

    private static void ClickControl(Window window, Control control)
    {
        var center = CenterInWindow(control, window);
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Left);
        window.MouseUp(center, MouseButton.Left);
    }

    private static void RightClickControl(Window window, Control control)
    {
        var center = CenterInWindow(control, window);
        window.MouseMove(center);
        window.MouseDown(center, MouseButton.Right);
        window.MouseUp(center, MouseButton.Right);
    }

    private static void PressKey(Window window, Key key, PhysicalKey physicalKey, string? symbol)
    {
        window.KeyPress(key, RawInputModifiers.None, physicalKey, symbol);
        window.KeyRelease(key, RawInputModifiers.None, physicalKey, symbol);
    }

    private static byte[] CaptureControlPixels(Window window, Control control)
    {
        using var frame = window.CaptureRenderedFrame() ?? throw new AssertFailedException("No rendered frame.");
        var origin = control.TranslatePoint(default, window) ?? throw new AssertFailedException($"{control} is detached.");
        var scale = window.RenderScaling;
        var x = Math.Clamp((int) Math.Floor(origin.X * scale), 0, frame.PixelSize.Width - 1);
        var y = Math.Clamp((int) Math.Floor(origin.Y * scale), 0, frame.PixelSize.Height - 1);
        var w = Math.Clamp((int) Math.Ceiling(control.Bounds.Width * scale), 1, frame.PixelSize.Width - x);
        var h = Math.Clamp((int) Math.Ceiling(control.Bounds.Height * scale), 1, frame.PixelSize.Height - y);
        var stride = w * 4;
        var data = new byte[stride * h];
        var buffer = Marshal.AllocHGlobal(data.Length);
        try
        {
            frame.CopyPixels(new PixelRect(x, y, w, h), buffer, data.Length, stride);
            Marshal.Copy(buffer, data, 0, data.Length);
            return data;
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    private static async Task UntilRenderedAsync(Window window, Func<bool> condition, int timeoutMs = 3000)
    {
        var stopwatch = Stopwatch.StartNew();
        while (stopwatch.ElapsedMilliseconds < timeoutMs)
        {
            window.UpdateLayout();
            Dispatcher.UIThread.RunJobs();
            AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
            using (var frame = window.CaptureRenderedFrame())
                Assert.IsNotNull(frame);
            if (condition())
                return;
            await Task.Delay(16);
        }

        Assert.IsTrue(condition(), "Timed out waiting for transition/render state.");
    }

    private static async Task RenderAsync(Window window)
    {
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        await Task.Delay(30);
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        using var frame = window.CaptureRenderedFrame();
        Assert.IsNotNull(frame);
    }

    private sealed class HeartItemModel : ObservableObject
    {
        public HeartButtonState State
        {
            get;
            set => SetProperty(ref field, value);
        }
    }
}
