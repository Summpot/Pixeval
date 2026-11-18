using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using AutoSettingsPage;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Documents;
using Avalonia.Controls.Notifications;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Media.Immutable;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;
using CommunityToolkit.Avalonia.Controls;
using Material3Expressive.Components;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Common.Logging;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Download;
using Pixeval.Extensions.Common;
using Pixeval.Extensions.Common.FormatProviders;
using Pixeval.Filters;
using Pixeval.Localization;
using Pixeval.Maho;
using Pixeval.Mako;
using Pixeval.Pixiv;
using Pixeval.Services.Background;
using Pixeval.Services.Core;
using Pixeval.Services.Media;
using Pixeval.Services.Network;
using Pixeval.Services.Update;
using Pixeval.Storage;
using Pixeval.ViewModels.Settings;
using Pixeval.ViewModels.Shell;
using Pixeval.ViewModels.Works;
using Pixeval.Views.Home;
using Pixeval.Views.Settings;
using Pixeval.Views.Shell;
using static Pixeval.Tests.Ui.NovelReaderValidation;
using ILogger = Pixeval.Extensions.Common.ILogger;
using InfoBar = Pixeval.Controls.InfoBar;
using InfoBarMode = Pixeval.Controls.InfoBarMode;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class SettingsDownloadAndMcpTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task DownloadSettingsControlsAndMacroEditorWorkAcrossThemesAndWidths() =>
        UiTestSession.RunAsync(TestContext, async sessionDir =>
        {
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            var clipboard = App.AppViewModel.AppServiceProvider.GetRequiredService<IClipboardService>();
            var subscriptionService = App.AppViewModel.AppServiceProvider.GetRequiredService<IWorkSubscriptionService>();
            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                foreach (var width in new[] { 360, 1000 })
                {
                    var defaults = new AppSettings();
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window
                    {
                        Width = width,
                        Height = 900,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);
                        Assert.IsInstanceOfType<TabViewContainer>(host.Shell);

                        var downloadGroup = vm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupDownloadHeader());
                        var subView = await OpenSubViewAsync(window, settingsPage, downloadGroup);

                        // 1) OverwriteDownloadedFile toggle & persistence
                        var overwriteCard = FindSettingsCardByToken(subView, nameof(DownloadSettingsGroup.OverwriteDownloadedFile));
                        var overwriteToggle = overwriteCard.GetVisualDescendants().OfType<ToggleSwitch>().Single();
                        var initialOverwrite = vm.AppSettings.DownloadSettings.OverwriteDownloadedFile;
                        await ToggleSwitchAsync(window, overwriteToggle);
                        Assert.AreEqual(!initialOverwrite, vm.AppSettings.DownloadSettings.OverwriteDownloadedFile);
                        Assert.AreEqual(!initialOverwrite, overwriteToggle.IsChecked);

                        // 2) MaxDownloadTaskConcurrencyLevel (1..Environment.ProcessorCount) live updates DownloadManager.ConcurrencyDegree
                        var concurrencyCard = FindSettingsCardByToken(subView, nameof(DownloadSettingsGroup.MaxDownloadTaskConcurrencyLevel));
                        var concurrencyNumeric = concurrencyCard.GetVisualDescendants().OfType<NumericUpDown>().Single();
                        Assert.AreEqual(1m, concurrencyNumeric.Minimum);
                        Assert.AreEqual((decimal) Environment.ProcessorCount, concurrencyNumeric.Maximum);
                        Assert.AreEqual(1m, concurrencyNumeric.Increment);
                        Assert.AreEqual("F0", concurrencyNumeric.FormatString);

                        var targetConcurrency = Environment.ProcessorCount > 1 ? Environment.ProcessorCount : 1;
                        await SetNumericValueAsync(window, concurrencyNumeric, targetConcurrency);
                        Assert.AreEqual(targetConcurrency, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                        Assert.AreEqual(targetConcurrency, App.AppViewModel.DownloadManager.ConcurrencyDegree);

                        if (Environment.ProcessorCount > 1)
                        {
                            await SetNumericValueAsync(window, concurrencyNumeric, 1);
                            Assert.AreEqual(1, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                            Assert.AreEqual(1, App.AppViewModel.DownloadManager.ConcurrencyDegree);

                            // Stepping below minimum keeps 1; stepping up increments by 1
                            Press(window, Key.Down, PhysicalKey.ArrowDown);
                            await RenderAsync(window);
                            Assert.AreEqual(1, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);

                            Press(window, Key.Up, PhysicalKey.ArrowUp);
                            await RenderAsync(window);
                            Assert.AreEqual(2, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                            Assert.AreEqual(2, App.AppViewModel.DownloadManager.ConcurrencyDegree);

                            // Out-of-bounds keyboard input must not overwrite valid value; arrow stepping stops at 1..ProcessorCount
                            await SetNumericValueAsync(window, concurrencyNumeric, 0);
                            Assert.AreEqual(2, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                            await SetNumericValueAsync(window, concurrencyNumeric, Environment.ProcessorCount + 10);
                            Assert.AreEqual(2, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);

                            await SetNumericValueAsync(window, concurrencyNumeric, Environment.ProcessorCount);
                            Assert.AreEqual(Environment.ProcessorCount, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                            Press(window, Key.Up, PhysicalKey.ArrowUp);
                            await RenderAsync(window);
                            Assert.AreEqual(Environment.ProcessorCount, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                            Assert.AreEqual(Environment.ProcessorCount, App.AppViewModel.DownloadManager.ConcurrencyDegree);
                        }

                        // 3) DownloadMacroSettingsExpander
                        var macroExpander = subView.GetVisualDescendants().OfType<DownloadMacroSettingsExpander>().Single();
                        await ExpandExpanderAsync(window, macroExpander);
                        Assert.IsTrue(macroExpander.IsExpanded);

                        var chips = macroExpander.GetVisualDescendants().OfType<AssistChip>().ToArray();
                        var expectedChipCount = DownloadMacroSettingsEntry.AvailableTransducerMacros.Count
                            + DownloadMacroSettingsEntry.AvailablePredicateMacros.Count;
                        Assert.HasCount(expectedChipCount, chips);

                        foreach (var chip in chips)
                        {
                            chip.BringIntoView();
                            window.UpdateLayout();
                            Dispatcher.UIThread.RunJobs();
                            Assert.IsFalse(string.IsNullOrWhiteSpace(chip.Content?.ToString()));
                            AssertWithinWindow(window, chip, $"Macro AssistChip '{chip.Content}' ({theme.Key}-{width})");
                        }

                        var transducerChip = chips.First(static c => Equals(c.Tag, "@{id}"));
                        await ActivateAsync(window, transducerChip);
                        await UntilAsync(() => host.Notifications.Any());
                        Assert.AreEqual("@{id}", await clipboard.GetTextAsync());
                        Assert.AreEqual("@{id}", await window.Clipboard!.TryGetTextAsync());
                        await DismissNotificationsAsync(window);

                        var predicateChip = chips.First(static c => Equals(c.Tag, "@{is_pic_set?:}"));
                        await ActivateAsync(window, predicateChip);
                        await UntilAsync(() => host.Notifications.Any());
                        Assert.AreEqual("@{is_pic_set?:}", await clipboard.GetTextAsync());
                        Assert.AreEqual("@{is_pic_set?:}", await window.Clipboard!.TryGetTextAsync());
                        await DismissNotificationsAsync(window);

                        var editor = macroExpander.FindControl<TextEditor>("DownloadPathMacroTextBox")!;
                        var editorBorder = editor.GetVisualAncestors().OfType<Border>().First();
                        var infoBar = macroExpander.FindControl<InfoBar>("DownloadMacroInvalidInfoBar")!;
                        var textBlocks = macroExpander.GetVisualDescendants().OfType<TextBlock>().ToArray();
                        var placeholderText = textBlocks.Single(tb =>
                            tb.Text == Strings.SettingsMainViewDownloadPathMacroTextBoxPlaceholderText());
                        var previewText = textBlocks.Single(static tb => tb.Inlines?.OfType<Run>().Any(static r => r.Name == "SinglePathBlock") is true);

                        Assert.AreEqual(macroExpander.Header?.ToString(), AutomationProperties.GetName(editor));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(AutomationProperties.GetName(editor)));
                        Assert.IsTrue(editor.Bounds.Height >= 44, $"Editor height {editor.Bounds.Height} must be >= 44.");
                        Assert.IsTrue(editorBorder.Bounds.Height >= 44, $"Editor border height {editorBorder.Bounds.Height} must be >= 44.");
                        Assert.AreEqual(new Thickness(1), editorBorder.BorderThickness);
                        Assert.IsTrue(macroExpander.TryFindResource("ControlCornerRadius", theme, out var controlCornerRadius));
                        Assert.IsTrue(macroExpander.TryFindResource("PixevalMonospaceFontFamily", theme, out var monospaceFont));
                        Assert.AreEqual((CornerRadius) controlCornerRadius!, editorBorder.CornerRadius);
                        Assert.AreEqual(monospaceFont, editor.FontFamily);

                        Assert.IsTrue(macroExpander.TryFindResource(MaterialTokens.Sys.Color.SurfaceContainerLowest, theme, out var surfaceLowest));
                        Assert.IsTrue(macroExpander.TryFindResource(MaterialTokens.Sys.Color.SurfaceContainerLow, theme, out var surfaceLow));
                        Assert.IsTrue(macroExpander.TryFindResource(MaterialTokens.Sys.Color.OutlineVariant, theme, out var outlineVariant));
                        Assert.IsTrue(macroExpander.TryFindResource(MaterialTokens.Sys.Color.OnSurfaceVariant, theme, out var onSurfaceVariant));
                        Assert.AreEqual((Color) surfaceLowest!, GetBrushColor(editorBorder.Background));
                        Assert.AreEqual((Color) outlineVariant!, GetBrushColor(editorBorder.BorderBrush));
                        Assert.AreEqual((Color) onSurfaceVariant!, GetBrushColor(placeholderText.Foreground));
                        Assert.IsTrue(Contrast(placeholderText.Foreground, new SolidColorBrush((Color) surfaceLow!)) >= 4.5,
                            $"Placeholder text contrast in {theme.Key} must be >= 4.5.");
                        Assert.AreEqual(1d, placeholderText.Opacity);
                        Assert.AreEqual(TextWrapping.Wrap, previewText.TextWrapping);

                        // Enter a long valid macro to verify all 4 sample runs, persistence, and 360-DIP wrapping
                        var longValidMacro = Path.Combine(
                            sessionDir,
                            "very_long_download_segment_for_wrapping_verification_0123456789",
                            "@{is_group?@{group_id}:}",
                            "@{is_pic_set?p@{pic_set_index}:}@{artist_name}_@{id}.@{ext}");
                        editor.Text = longValidMacro;
                        await RenderAsync(window);

                        Assert.IsFalse(infoBar.IsVisible);
                        Assert.AreEqual(longValidMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);

                        var singleRun = previewText.Inlines!.OfType<Run>().Single(r => r.Name == "SinglePathBlock");
                        var animatedRun = previewText.Inlines!.OfType<Run>().Single(r => r.Name == "AnimatedPathBlock");
                        var setRun = previewText.Inlines!.OfType<Run>().Single(r => r.Name == "SetPathBlock");
                        var novelRun = previewText.Inlines!.OfType<Run>().Single(r => r.Name == "NovelPathBlock");
                        Assert.IsFalse(string.IsNullOrWhiteSpace(singleRun.Text));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(animatedRun.Text));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(setRun.Text));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(novelRun.Text));
                        StringAssert.EndsWith(singleRun.Text!, ".png");
                        StringAssert.EndsWith(animatedRun.Text!, ".png");
                        StringAssert.EndsWith(setRun.Text!, ".png");
                        StringAssert.EndsWith(novelRun.Text!, ".png");
                        Assert.AreNotEqual(singleRun.Text, setRun.Text);

                        foreach (var control in new Control[] { macroExpander, editorBorder, editor, placeholderText, previewText })
                        {
                            control.BringIntoView();
                            window.UpdateLayout();
                            Dispatcher.UIThread.RunJobs();
                            AssertWithinWindow(window, control, $"{control.GetType().Name} ({theme.Key}-{width})");
                        }

                        // Blank & whitespace macro must show localized error and preserve last valid DownloadPathMacro
                        var expectedBlankText = Strings.SettingsMainViewDownloadMacroInvalidInfoBarInputCannotBeBlank();
                        Assert.IsFalse(string.IsNullOrWhiteSpace(expectedBlankText));
                        foreach (var blank in new[] { "", "   \n  " })
                        {
                            editor.Text = blank;
                            await RenderAsync(window);
                            Assert.IsTrue(infoBar.IsVisible);
                            Assert.AreEqual(InfoBarMode.Error, infoBar.Mode);
                            Assert.AreEqual(expectedBlankText, infoBar.Text);
                            Assert.AreEqual(longValidMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);
                            infoBar.BringIntoView();
                            window.UpdateLayout();
                            AssertWithinWindow(window, infoBar, $"Blank InfoBar ({theme.Key}-{width})");
                        }

                        // Syntax-error macro must show localized diagnostic with position and preserve last valid DownloadPathMacro
                        const string invalidMacro = "@{unknown_macro_xyz}";
                        var expectedSyntaxText = Strings.MacroParserMessageWithPositionFormatted(
                            message: Strings.MacroParserUnknownMacroName(macroName: "unknown_macro_xyz"),
                            position: 3);
                        editor.Text = invalidMacro;
                        await RenderAsync(window);
                        Assert.IsTrue(infoBar.IsVisible);
                        Assert.AreEqual(InfoBarMode.Error, infoBar.Mode);
                        Assert.AreEqual(expectedSyntaxText, infoBar.Text);
                        Assert.AreEqual(longValidMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);
                        infoBar.BringIntoView();
                        window.UpdateLayout();
                        AssertWithinWindow(window, infoBar, $"Syntax-error InfoBar ({theme.Key}-{width})");

                        // Unclosed brace syntax error via real keyboard typing
                        editor.Text = "";
                        Assert.IsTrue(editor.TextArea.Focus());
                        window.KeyTextInput("@{id");
                        await RenderAsync(window);
                        Assert.IsTrue(infoBar.IsVisible);
                        Assert.AreEqual(longValidMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);

                        // Recovering to valid macro hides InfoBar and updates DownloadPathMacro
                        var recoveredMacro = Path.Combine(sessionDir, "recovered", "@{artist_id}_@{id}.@{ext}");
                        editor.Text = recoveredMacro;
                        await RenderAsync(window);
                        Assert.IsFalse(infoBar.IsVisible);
                        Assert.AreEqual(recoveredMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);
                        using (var frame = window.CaptureRenderedFrame())
                            Assert.IsNotNull(frame);

                        // 4) EnableSubscriptionDaemon & SubscriptionDaemonIntervalMinutes
                        var daemonCard = FindSettingsCardByToken(subView, nameof(DownloadSettingsGroup.EnableSubscriptionDaemon));
                        var daemonToggle = daemonCard.GetVisualDescendants().OfType<ToggleSwitch>().Single();
                        daemonToggle.BringIntoView();
                        window.UpdateLayout();
                        AssertWithinWindow(window, daemonToggle, $"EnableSubscriptionDaemon ({theme.Key}-{width})");
                        Assert.IsTrue(vm.AppSettings.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.IsTrue(subscriptionService.IsDaemonRunning);

                        await ToggleSwitchAsync(window, daemonToggle);
                        Assert.IsFalse(vm.AppSettings.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.IsFalse(daemonToggle.IsChecked);
                        Assert.IsFalse(subscriptionService.IsDaemonRunning);

                        await ToggleSwitchAsync(window, daemonToggle);
                        Assert.IsTrue(vm.AppSettings.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.IsTrue(subscriptionService.IsDaemonRunning);

                        await ToggleSwitchAsync(window, daemonToggle);
                        Assert.IsFalse(vm.AppSettings.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.IsFalse(subscriptionService.IsDaemonRunning);

                        var intervalCard = FindSettingsCardByToken(subView, nameof(DownloadSettingsGroup.SubscriptionDaemonIntervalMinutes));
                        var intervalNumeric = intervalCard.GetVisualDescendants().OfType<NumericUpDown>().Single();
                        intervalNumeric.BringIntoView();
                        window.UpdateLayout();
                        AssertWithinWindow(window, intervalNumeric, $"SubscriptionDaemonIntervalMinutes ({theme.Key}-{width})");
                        Assert.AreEqual(1m, intervalNumeric.Minimum);
                        Assert.AreEqual(1440m, intervalNumeric.Maximum);
                        Assert.AreEqual(5m, intervalNumeric.Increment);
                        Assert.AreEqual("F0", intervalNumeric.FormatString);
                        Assert.AreEqual(30, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        await SetNumericValueAsync(window, intervalNumeric, 60);
                        Assert.AreEqual(60, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        await SetNumericValueAsync(window, intervalNumeric, 0);
                        Assert.AreEqual(60, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);
                        await SetNumericValueAsync(window, intervalNumeric, 2000);
                        Assert.AreEqual(60, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        await SetNumericValueAsync(window, intervalNumeric, 1);
                        Assert.AreEqual(1, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);
                        Press(window, Key.Down, PhysicalKey.ArrowDown);
                        await RenderAsync(window);
                        Assert.AreEqual(1, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual(6, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        await SetNumericValueAsync(window, intervalNumeric, 1440);
                        Assert.AreEqual(1440, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);
                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual(1440, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        await SetNumericValueAsync(window, intervalNumeric, 45);
                        Assert.AreEqual(45, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        // 5) WorkSubscriptionsSettingsExpander is present and expandable
                        var subscriptionsExpander = subView.GetVisualDescendants().OfType<WorkSubscriptionsSettingsExpander>().Single();
                        await ExpandExpanderAsync(window, subscriptionsExpander);
                        Assert.IsTrue(subscriptionsExpander.IsExpanded);
                        AssertWithinWindow(window, subscriptionsExpander, $"WorkSubscriptionsSettingsExpander ({theme.Key}-{width})");

                        // 6) YAML save/reload persistence and LocalValueReset
                        AppInfo.SaveSettings(vm.AppSettings);
                        var reloaded = AppInfo.LoadAppSettings(logger)!;
                        Assert.AreEqual(!initialOverwrite, reloaded.DownloadSettings.OverwriteDownloadedFile);
                        Assert.AreEqual(vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel, reloaded.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                        Assert.AreEqual(recoveredMacro, reloaded.DownloadSettings.DownloadPathMacro);
                        Assert.IsFalse(reloaded.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.AreEqual(45, reloaded.DownloadSettings.SubscriptionDaemonIntervalMinutes);

                        foreach (var entry in downloadGroup)
                            entry.LocalValueReset(defaults);
                        await RenderAsync(window);
                        Assert.AreEqual(defaults.DownloadSettings.OverwriteDownloadedFile, vm.AppSettings.DownloadSettings.OverwriteDownloadedFile);
                        Assert.AreEqual(defaults.DownloadSettings.MaxDownloadTaskConcurrencyLevel, vm.AppSettings.DownloadSettings.MaxDownloadTaskConcurrencyLevel);
                        Assert.AreEqual(defaults.DownloadSettings.DownloadPathMacro, vm.AppSettings.DownloadSettings.DownloadPathMacro);
                        Assert.AreEqual(defaults.DownloadSettings.EnableSubscriptionDaemon, vm.AppSettings.DownloadSettings.EnableSubscriptionDaemon);
                        Assert.AreEqual(defaults.DownloadSettings.SubscriptionDaemonIntervalMinutes, vm.AppSettings.DownloadSettings.SubscriptionDaemonIntervalMinutes);
                        Assert.IsTrue(subscriptionService.IsDaemonRunning);

                        await NavigateBackAsync(window, settingsPage);
                    }
                    finally
                    {
                        window.Close();
                    }
                }
        });

    [TestMethod]
    public async Task MacroEditorColorizerUsesImmutableBrushesAndRendersAcrossSessions()
    {
        var brushesField = typeof(MacroEditorColorizer).GetField("_HighlightBrushes", BindingFlags.NonPublic | BindingFlags.Static)!;
        var errorField = typeof(MacroEditorColorizer).GetField("_ErrorBackgroundBrush", BindingFlags.NonPublic | BindingFlags.Static)!;
        var highlightBrushes = Assert.IsInstanceOfType<IReadOnlyList<ImmutableSolidColorBrush>>(brushesField.GetValue(null));
        Assert.IsTrue(highlightBrushes.Count > 0);
        foreach (var brush in highlightBrushes)
            Assert.IsInstanceOfType<ImmutableSolidColorBrush>(brush);
        Assert.IsInstanceOfType<ImmutableSolidColorBrush>(errorField.GetValue(null));

        foreach (var (culture, theme) in new[] { ("zh-Hans", ThemeVariant.Light), ("en-US", ThemeVariant.Dark) })
            await UiTestSession.RunAsync(TestContext, async _sessionDir =>
            {
                var settingsPage = UiTestSession.Create<SettingsPage>();
                var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                var host = new PageTestHost { Content = settingsPage };
                var window = new Window
                {
                    Width = 800,
                    Height = 800,
                    RequestedThemeVariant = theme,
                    Content = host.Shell
                };
                try
                {
                    window.Show();
                    await RenderAsync(window);
                    var downloadGroup = vm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupDownloadHeader());
                    var subView = await OpenSubViewAsync(window, settingsPage, downloadGroup);
                    var macroExpander = subView.GetVisualDescendants().OfType<DownloadMacroSettingsExpander>().Single();
                    await ExpandExpanderAsync(window, macroExpander);

                    var editor = macroExpander.FindControl<TextEditor>("DownloadPathMacroTextBox")!;
                    Assert.IsTrue(editor.TextArea.TextView.LineTransformers.OfType<MacroEditorColorizer>().Any());

                    editor.Text = "@{is_group?@{group_id}:}/@{is_pic_set?@{pic_set_index}:}.@{ext}";
                    await RenderAsync(window);
                    using (var validFrame = window.CaptureRenderedFrame())
                        Assert.IsNotNull(validFrame);

                    editor.Text = "@{unknown_in_session}";
                    await RenderAsync(window);
                    using (var errorFrame = window.CaptureRenderedFrame())
                        Assert.IsNotNull(errorFrame);
                }
                finally
                {
                    window.Close();
                }
            }, culture);
    }

    [TestMethod]
    public Task DownloadFormatsSupportBuiltInsActiveExtensionsAndFallbackToDefault() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            var extensionService = App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();

            // 1) Built-in format tokens without active format provider extensions
            var settingsPage = UiTestSession.Create<SettingsPage>();
            var vm = (SettingsPageViewModel) settingsPage.DataContext!;
            var host = new PageTestHost { Content = settingsPage };
            var window = new Window { Width = 360, Height = 850, Content = host.Shell };
            try
            {
                window.Show();
                await RenderAsync(window);
                var downloadGroup = vm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupDownloadHeader());
                var subView = await OpenSubViewAsync(window, settingsPage, downloadGroup);
                var formatsExpander = subView.GetVisualDescendants().OfType<MultiValuesSettingsExpander>()
                    .Single(e => e.Header?.ToString() == Strings.AppSettingsWorkDownloadFormatEntryHeader());
                await ExpandExpanderAsync(window, formatsExpander);

                var combos = formatsExpander.GetVisualDescendants().OfType<EnumComboBox>().ToArray();
                Assert.HasCount(3, combos);
                foreach (var combo in combos)
                {
                    combo.BringIntoView();
                    window.UpdateLayout();
                    AssertWithinWindow(window, combo, "DownloadFormats EnumComboBox (360)");
                }

                var illCombo = combos[0];
                var ugoiraCombo = combos[1];
                var novelCombo = combos[2];

                Assert.IsTrue(((IEnumerable<IReadOnlyStringPair<object>>) illCombo.ItemsSource!).Any(item =>
                    Equals(item.Value, IllustrationDownloadFormatToken.BuiltIn(IllustrationDownloadFormat.Original))));
                Assert.IsTrue(((IEnumerable<IReadOnlyStringPair<object>>) ugoiraCombo.ItemsSource!).Any(item =>
                    Equals(item.Value, UgoiraDownloadFormatToken.BuiltIn(UgoiraDownloadFormat.Original))));

                var novelItems = ((IEnumerable<IReadOnlyStringPair<object>>) novelCombo.ItemsSource!).ToArray();
                Assert.IsTrue(novelItems.Any(i => Equals(i.Value, NovelDownloadFormatToken.BuiltIn(NovelDownloadFormat.OriginalTxt))));
                Assert.IsTrue(novelItems.Any(i => Equals(i.Value, NovelDownloadFormatToken.BuiltIn(NovelDownloadFormat.Html))));
                Assert.IsTrue(novelItems.Any(i => Equals(i.Value, NovelDownloadFormatToken.BuiltIn(NovelDownloadFormat.Md))));

                novelCombo.SelectedItem = novelItems.Single(i => Equals(i.Value, NovelDownloadFormatToken.BuiltIn(NovelDownloadFormat.Html)));
                await RenderAsync(window);
                Assert.AreEqual(nameof(NovelDownloadFormat.Html), vm.AppSettings.DownloadSettings.DownloadFormats.NovelDownloadFormat);

                novelCombo.SelectedItem = novelItems.Single(i => Equals(i.Value, NovelDownloadFormatToken.BuiltIn(NovelDownloadFormat.Md)));
                await RenderAsync(window);
                Assert.AreEqual(nameof(NovelDownloadFormat.Md), vm.AppSettings.DownloadSettings.DownloadFormats.NovelDownloadFormat);
            }
            finally
            {
                window.Close();
            }

            // 2) Active format provider extensions register and persist extension tokens
            var staticProvider = new TestStaticImageFormatProvider();
            var animatedProvider = new TestAnimatedImageFormatProvider();
            var novelProvider = new TestNovelFormatProvider();
            using var extensionHost = new ExtensionsHostModel(new TestFormatExtensionHost(staticProvider, animatedProvider, novelProvider), []);
            extensionService.HostModels.Add(extensionHost);
            try
            {
                var extPage = UiTestSession.Create<SettingsPage>();
                var extVm = (SettingsPageViewModel) extPage.DataContext!;
                var extHost = new PageTestHost { Content = extPage };
                var extWindow = new Window { Width = 1000, Height = 850, Content = extHost.Shell };
                try
                {
                    extWindow.Show();
                    await RenderAsync(extWindow);
                    var downloadGroup = extVm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupDownloadHeader());
                    var subView = await OpenSubViewAsync(extWindow, extPage, downloadGroup);
                    var formatsExpander = subView.GetVisualDescendants().OfType<MultiValuesSettingsExpander>()
                        .Single(e => e.Header?.ToString() == Strings.AppSettingsWorkDownloadFormatEntryHeader());
                    await ExpandExpanderAsync(extWindow, formatsExpander);

                    var combos = formatsExpander.GetVisualDescendants().OfType<EnumComboBox>().ToArray();
                    SelectByValue(combos[0], IllustrationDownloadFormatToken.Extension(staticProvider));
                    SelectByValue(combos[1], UgoiraDownloadFormatToken.Extension(animatedProvider));
                    SelectByValue(combos[2], NovelDownloadFormatToken.Extension(novelProvider));
                    await RenderAsync(extWindow);

                    var formats = extVm.AppSettings.DownloadSettings.DownloadFormats;
                    Assert.AreEqual("extension:.tstimg", formats.IllustrationDownloadFormat);
                    Assert.AreEqual("extension:.tstugo", formats.UgoiraDownloadFormat);
                    Assert.AreEqual("extension:.tstnov", formats.NovelDownloadFormat);

                    AppInfo.SaveAppSettings(extVm.AppSettings);
                    var reloaded = AppInfo.LoadAppSettings(logger)!;
                    Assert.AreEqual("extension:.tstimg", reloaded.DownloadSettings.DownloadFormats.IllustrationDownloadFormat);
                    Assert.AreEqual("extension:.tstugo", reloaded.DownloadSettings.DownloadFormats.UgoiraDownloadFormat);
                    Assert.AreEqual("extension:.tstnov", reloaded.DownloadSettings.DownloadFormats.NovelDownloadFormat);
                }
                finally
                {
                    extWindow.Close();
                }
            }
            finally
            {
                _ = extensionService.HostModels.Remove(extensionHost);
            }

            // 3) When the extension format provider is no longer active, UI and entries fall back to Default
            var directFormats = new DownloadFormatsSettings
            {
                IllustrationDownloadFormat = "extension:.tstimg",
                UgoiraDownloadFormat = "extension:.tstugo",
                NovelDownloadFormat = "extension:.tstnov"
            };
            Assert.AreEqual(IllustrationDownloadFormatToken.Default, new IllustrationDownloadFormatSettingsEntry(directFormats, extensionService).Value);
            Assert.AreEqual(UgoiraDownloadFormatToken.Default, new UgoiraDownloadFormatSettingsEntry(directFormats, extensionService).Value);
            Assert.AreEqual(NovelDownloadFormatToken.Default, new NovelDownloadFormatSettingsEntry(directFormats, extensionService).Value);

            var fallbackPage = UiTestSession.Create<SettingsPage>();
            var fallbackVm = (SettingsPageViewModel) fallbackPage.DataContext!;
            var fallbackHost = new PageTestHost { Content = fallbackPage };
            var fallbackWindow = new Window { Width = 1000, Height = 850, Content = fallbackHost.Shell };
            try
            {
                fallbackWindow.Show();
                await RenderAsync(fallbackWindow);
                var downloadGroup = fallbackVm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupDownloadHeader());
                var formatsEntry = downloadGroup.OfType<IMultiValuesSettingsEntry>()
                    .Single(e => e.Header == Strings.AppSettingsWorkDownloadFormatEntryHeader());
                var illEntry = formatsEntry.Entries.OfType<IllustrationDownloadFormatSettingsEntry>().Single();
                var ugoiraEntry = formatsEntry.Entries.OfType<UgoiraDownloadFormatSettingsEntry>().Single();
                var novelEntry = formatsEntry.Entries.OfType<NovelDownloadFormatSettingsEntry>().Single();

                Assert.AreEqual(IllustrationDownloadFormatToken.Default, illEntry.Value);
                Assert.AreEqual(UgoiraDownloadFormatToken.Default, ugoiraEntry.Value);
                Assert.AreEqual(NovelDownloadFormatToken.Default, novelEntry.Value);

                var subView = await OpenSubViewAsync(fallbackWindow, fallbackPage, downloadGroup);
                var formatsExpander = subView.GetVisualDescendants().OfType<MultiValuesSettingsExpander>()
                    .Single(e => e.Header?.ToString() == Strings.AppSettingsWorkDownloadFormatEntryHeader());
                await ExpandExpanderAsync(fallbackWindow, formatsExpander);

                var combos = formatsExpander.GetVisualDescendants().OfType<EnumComboBox>().ToArray();
                Assert.AreEqual(IllustrationDownloadFormatToken.Default, combos[0].SelectedEnum);
                Assert.AreEqual(UgoiraDownloadFormatToken.Default, combos[1].SelectedEnum);
                Assert.AreEqual(NovelDownloadFormatToken.Default, combos[2].SelectedEnum);
            }
            finally
            {
                fallbackWindow.Close();
            }
        });

    [TestMethod]
    public Task McpSettingsInvokeFakeServiceSwallowErrorsAndPersistAcrossThemesAndWidths() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            var fakeMcp = new FakePixevalMcpService();
            using var serviceOverride = OverrideMcpService(fakeMcp);
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();

            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                foreach (var width in new[] { 360, 1000 })
                {
                    var defaults = new AppSettings();
                    var settingsPage = UiTestSession.Create<SettingsPage>();
                    var vm = (SettingsPageViewModel) settingsPage.DataContext!;
                    var host = new PageTestHost { Content = settingsPage };
                    var window = new Window
                    {
                        Width = width,
                        Height = 850,
                        RequestedThemeVariant = theme,
                        Content = host.Shell
                    };
                    try
                    {
                        window.Show();
                        await RenderAsync(window);

                        var mcpGroup = vm.LocalGroups.Single(g => g.Header == Strings.AppSettingsSettingsGroupMcpHeader());
                        var subView = await OpenSubViewAsync(window, settingsPage, mcpGroup);

                        var enableCard = FindSettingsCardByToken(subView, nameof(McpSettingsGroup.EnableServer));
                        var portCard = FindSettingsCardByToken(subView, nameof(McpSettingsGroup.Port));
                        var writeToolsCard = FindSettingsCardByToken(subView, nameof(McpSettingsGroup.EnableWriteTools));
                        var maxBinaryCard = FindSettingsCardByToken(subView, nameof(McpSettingsGroup.MaxBinaryResourceMegabytes));

                        var enableToggle = enableCard.GetVisualDescendants().OfType<ToggleSwitch>().Single();
                        var portNumeric = portCard.GetVisualDescendants().OfType<NumericUpDown>().Single();
                        var writeToolsToggle = writeToolsCard.GetVisualDescendants().OfType<ToggleSwitch>().Single();
                        var maxBinaryNumeric = maxBinaryCard.GetVisualDescendants().OfType<NumericUpDown>().Single();

                        foreach (var control in new Control[] { enableToggle, portNumeric, writeToolsToggle, maxBinaryNumeric })
                        {
                            control.BringIntoView();
                            window.UpdateLayout();
                            AssertWithinWindow(window, control, $"MCP control ({theme.Key}-{width})");
                        }

                        Assert.IsFalse(vm.AppSettings.McpSettings.EnableServer);
                        Assert.AreEqual((ushort) 52163, vm.AppSettings.McpSettings.Port);
                        Assert.AreEqual(1m, portNumeric.Minimum);
                        Assert.AreEqual(65535m, portNumeric.Maximum);
                        Assert.AreEqual(1m, portNumeric.Increment);

                        Assert.IsFalse(vm.AppSettings.McpSettings.EnableWriteTools);
                        Assert.AreEqual(1m, maxBinaryNumeric.Minimum);
                        Assert.AreEqual(2047m, maxBinaryNumeric.Maximum);
                        Assert.AreEqual(1m, maxBinaryNumeric.Increment);

                        // Toggle EnableServer -> ApplySettingsAsync invoked
                        var callsBefore = fakeMcp.ApplySettingsCallCount;
                        await ToggleSwitchAsync(window, enableToggle);
                        await UntilAsync(() => fakeMcp.ApplySettingsCallCount == callsBefore + 1);
                        Assert.IsTrue(vm.AppSettings.McpSettings.EnableServer);
                        Assert.AreEqual(0, fakeMcp.StartCallCount);

                        // Change Port -> ApplySettingsAsync invoked and bounds enforced (1..65535)
                        callsBefore = fakeMcp.ApplySettingsCallCount;
                        await SetNumericValueAsync(window, portNumeric, 52164);
                        await UntilAsync(() => fakeMcp.ApplySettingsCallCount == callsBefore + 1);
                        Assert.AreEqual((ushort) 52164, vm.AppSettings.McpSettings.Port);

                        await SetNumericValueAsync(window, portNumeric, 0);
                        Assert.AreEqual((ushort) 52164, vm.AppSettings.McpSettings.Port);
                        await SetNumericValueAsync(window, portNumeric, 70000);
                        Assert.AreEqual((ushort) 52164, vm.AppSettings.McpSettings.Port);

                        await SetNumericValueAsync(window, portNumeric, 1);
                        await UntilAsync(() => fakeMcp.ApplySettingsCallCount == callsBefore + 2);
                        Assert.AreEqual((ushort) 1, vm.AppSettings.McpSettings.Port);
                        Press(window, Key.Down, PhysicalKey.ArrowDown);
                        await RenderAsync(window);
                        Assert.AreEqual((ushort) 1, vm.AppSettings.McpSettings.Port);

                        await SetNumericValueAsync(window, portNumeric, 65535);
                        await UntilAsync(() => fakeMcp.ApplySettingsCallCount == callsBefore + 3);
                        Assert.AreEqual((ushort) 65535, vm.AppSettings.McpSettings.Port);
                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual((ushort) 65535, vm.AppSettings.McpSettings.Port);

                        // Service error in ApplySettingsAsync must be swallowed & logged without crashing UI
                        var loggedTcs = new TaskCompletionSource<LogModel>(TaskCreationOptions.RunContinuationsAsynchronously);
                        bool OnLogging(FileLogger sender, LogModel model)
                        {
                            if (model.Message == "Failed to apply Pixeval MCP settings")
                                _ = loggedTcs.TrySetResult(model);
                            return false;
                        }

                        logger.Logging += OnLogging;
                        try
                        {
                            fakeMcp.ExceptionToThrow = new InvalidOperationException("Simulated MCP failure");
                            callsBefore = fakeMcp.ApplySettingsCallCount;
                            await ToggleSwitchAsync(window, enableToggle);
                            await UntilAsync(() => fakeMcp.ApplySettingsCallCount == callsBefore + 1);
                            var logModel = await loggedTcs.Task.WaitAsync(TimeSpan.FromSeconds(5));
                            Assert.AreEqual("Error", logModel.Level);
                            Assert.AreEqual("Simulated MCP failure", logModel.Exception?.Message);
                        }
                        finally
                        {
                            logger.Logging -= OnLogging;
                            fakeMcp.ExceptionToThrow = null;
                        }

                        // EnableWriteTools & MaxBinaryResourceMegabytes bounds (1..2047)
                        await ToggleSwitchAsync(window, writeToolsToggle);
                        Assert.IsTrue(vm.AppSettings.McpSettings.EnableWriteTools);

                        await SetNumericValueAsync(window, maxBinaryNumeric, 0);
                        Assert.AreEqual(50, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);
                        await SetNumericValueAsync(window, maxBinaryNumeric, 4096);
                        Assert.AreEqual(50, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);

                        await SetNumericValueAsync(window, maxBinaryNumeric, 1);
                        Assert.AreEqual(1, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);
                        Press(window, Key.Down, PhysicalKey.ArrowDown);
                        await RenderAsync(window);
                        Assert.AreEqual(1, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);

                        await SetNumericValueAsync(window, maxBinaryNumeric, 2047);
                        Assert.AreEqual(2047, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);
                        Press(window, Key.Up, PhysicalKey.ArrowUp);
                        await RenderAsync(window);
                        Assert.AreEqual(2047, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);

                        await SetNumericValueAsync(window, maxBinaryNumeric, 256);
                        Assert.AreEqual(256, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);

                        // Re-enable server at valid custom port for YAML save/reload check
                        await ToggleSwitchAsync(window, enableToggle);
                        await SetNumericValueAsync(window, portNumeric, 53000);
                        await RenderAsync(window);

                        AppInfo.SaveAppSettings(vm.AppSettings);
                        var reloaded = AppInfo.LoadAppSettings(logger)!;
                        Assert.AreEqual(vm.AppSettings.McpSettings.EnableServer, reloaded.McpSettings.EnableServer);
                        Assert.AreEqual((ushort) 53000, reloaded.McpSettings.Port);
                        Assert.IsTrue(reloaded.McpSettings.EnableWriteTools);
                        Assert.AreEqual(256, reloaded.McpSettings.MaxBinaryResourceMegabytes);

                        // LocalValueReset restores defaults
                        foreach (var entry in mcpGroup)
                            entry.LocalValueReset(defaults);
                        await RenderAsync(window);
                        Assert.AreEqual(defaults.McpSettings.EnableServer, vm.AppSettings.McpSettings.EnableServer);
                        Assert.AreEqual(McpSettingsGroup.DefaultPort, vm.AppSettings.McpSettings.Port);
                        Assert.AreEqual(defaults.McpSettings.EnableWriteTools, vm.AppSettings.McpSettings.EnableWriteTools);
                        Assert.AreEqual(defaults.McpSettings.MaxBinaryResourceMegabytes, vm.AppSettings.McpSettings.MaxBinaryResourceMegabytes);
                        Assert.AreEqual(0, fakeMcp.StartCallCount);

                        await NavigateBackAsync(window, settingsPage);
                    }
                    finally
                    {
                        window.Close();
                    }
                }
        });

    private static async Task<SettingsSubView> OpenSubViewAsync(Window window, SettingsPage settingsPage, ISettingsGroup group)
    {
        var mainView = (SettingsMainView) settingsPage.CurrentPage!;
        var card = mainView.GetVisualDescendants().OfType<SettingsCard>()
            .Single(candidate => ReferenceEquals(candidate.DataContext, group));
        card.BringIntoView();
        await RenderAsync(window);
        card.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, card));
        await UntilAsync(() => settingsPage.CurrentPage is SettingsSubView);
        await Task.Delay(350);
        await RenderAsync(window);
        return (SettingsSubView) settingsPage.CurrentPage!;
    }

    private static async Task NavigateBackAsync(Window window, NavigationPage navigationPage)
    {
        var backButton = navigationPage.GetVisualDescendants().OfType<Button>()
            .Single(static button => button.Name == "PART_BackButton");
        await ActivateAsync(window, backButton);
        await UntilAsync(() => navigationPage.CurrentPage is SettingsMainView);
        await RenderAsync(window);
    }

    private static SettingsCard FindSettingsCardByToken(SettingsSubView subView, string token) =>
        subView.GetVisualDescendants().OfType<SettingsCard>()
            .Single(card => Equals(card.Tag, token));

    private static async Task ExpandExpanderAsync(Window window, SettingsExpander expander)
    {
        var header = expander.GetVisualDescendants().OfType<ToggleButton>()
            .Single(static button => button.Name == "ExpanderHeader");
        header.BringIntoView();
        await RenderAsync(window);
        if (!expander.IsExpanded)
        {
            await ActivateAsync(window, header);
            await Task.Delay(350);
            await RenderAsync(window);
        }
    }

    private static async Task ToggleSwitchAsync(Window window, ToggleSwitch toggle)
    {
        toggle.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(toggle.Focus(NavigationMethod.Tab));
        Press(window, Key.Space, PhysicalKey.Space);
        await RenderAsync(window);
    }

    private static async Task SetNumericValueAsync(Window window, NumericUpDown numeric, int value)
    {
        numeric.BringIntoView();
        await RenderAsync(window);
        var textBox = numeric.GetVisualDescendants().OfType<TextBox>().Single();
        Assert.IsTrue(textBox.Focus(NavigationMethod.Tab));
        textBox.SelectAll();
        window.KeyTextInput(value.ToString());
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
    }

    private static void SelectByValue(EnumComboBox comboBox, object value)
    {
        var items = ((IEnumerable<IReadOnlyStringPair<object>>) comboBox.ItemsSource!).ToArray();
        comboBox.SelectedItem = items.Single(item => Equals(item.Value, value));
    }

    private static async Task DismissNotificationsAsync(Window window)
    {
        await RenderAsync(window);
        foreach (var card in window.GetVisualDescendants().OfType<NotificationCard>().ToArray())
        {
            if (!card.IsClosing)
            {
                var close = card.GetVisualDescendants().OfType<Button>().Single(static b => b.Name == "PART_CloseButton");
                Assert.IsTrue(close.Focus(NavigationMethod.Tab));
                Press(window, Key.Space, PhysicalKey.Space);
            }
            await UntilAsync(() => !window.GetVisualDescendants().Contains(card));
        }
    }

    private static void AssertWithinWindow(Window window, Control control, string context)
    {
        var point = control.TranslatePoint(default, window);
        Assert.IsTrue(point is { } p
            && control.Bounds.Width > 0
            && p.X >= -1
            && p.X + control.Bounds.Width <= window.ClientSize.Width + 1,
            $"{context} exceeded window width {window.ClientSize.Width}: point={point}, bounds={control.Bounds}");
    }

    private static Color GetBrushColor(IBrush? brush) =>
        Assert.IsInstanceOfType<ISolidColorBrush>(brush).Color;

    private static double Contrast(IBrush? foreground, IBrush? background)
    {
        var first = Luminance(GetBrushColor(foreground));
        var second = Luminance(GetBrushColor(background));
        return (Math.Max(first, second) + 0.05) / (Math.Min(first, second) + 0.05);

        static double Luminance(Color color) =>
            0.2126 * Linear(color.R) + 0.7152 * Linear(color.G) + 0.0722 * Linear(color.B);

        static double Linear(byte value) =>
            value / 255d <= 0.04045 ? value / 255d / 12.92 : Math.Pow((value / 255d + 0.055) / 1.055, 2.4);
    }

    private static IDisposable OverrideMcpService(IPixevalMcpService fakeService)
    {
        var originalProvider = App.AppViewModel.AppServiceProvider;
        var overrideProvider = new ServiceCollection()
            .AddSingleton(fakeService)
            .AddSingleton(originalProvider.GetRequiredService<FileLogger>())
            .AddSingleton(originalProvider.GetRequiredService<AppSettings>())
            .AddSingleton(originalProvider.GetRequiredService<LoginContext>())
            .AddSingleton(originalProvider.GetRequiredService<GitHubService>())
            .AddSingleton(originalProvider.GetRequiredService<SearchHistorySession>())
            .AddSingleton(originalProvider.GetRequiredService<HomePageCardSession>())
            .AddSingleton(originalProvider.GetRequiredService<NavigationMenuDocument>())
            .AddSingleton(originalProvider.GetRequiredService<INetworkRuntime>())
            .AddSingleton(originalProvider.GetRequiredService<PixevalSettings>())
            .AddSingleton(originalProvider.GetRequiredService<MakoClient>())
            .AddSingleton(originalProvider.GetRequiredService<MahoClient>())
            .AddSingleton(originalProvider.GetRequiredService<StorageEngine>())
            .AddSingleton(originalProvider.GetRequiredService<DownloadManager>())
            .AddSingleton(originalProvider.GetRequiredService<IUserSessionService>())
            .AddSingleton(originalProvider.GetRequiredService<IImageProviderService>())
            .AddSingleton(originalProvider.GetRequiredService<IArtworkActionService>())
            .AddSingleton(originalProvider.GetRequiredService<IUiHost>())
            .AddSingleton(originalProvider.GetRequiredService<INotificationService>())
            .AddSingleton(originalProvider.GetRequiredService<IDialogService>())
            .AddSingleton(originalProvider.GetRequiredService<IClipboardService>())
            .AddSingleton(originalProvider.GetRequiredService<IStoragePickerService>())
            .AddSingleton(originalProvider.GetRequiredService<ILauncherService>())
            .AddSingleton(originalProvider.GetRequiredService<INavigationService>())
            .AddSingleton(originalProvider.GetRequiredService<IAppUpdateNotificationCoordinator>())
            .AddSingleton(originalProvider.GetRequiredService<IWindowActivationService>())
            .AddSingleton(originalProvider.GetRequiredService<HomeCardDefinitions>())
            .AddSingleton(originalProvider.GetRequiredService<WorkCommands>())
            .AddSingleton(originalProvider.GetRequiredService<LocalizedFilterSession>())
            .AddSingleton(originalProvider.GetRequiredService<IBlockedContentService>())
            .AddSingleton(originalProvider.GetRequiredService<WorkSubscriptionDownloadService>())
            .AddSingleton(originalProvider.GetRequiredService<IWorkSubscriptionService>())
            .AddSingleton(originalProvider.GetRequiredService<ExtensionService>())
            .AddTransient<SettingsPageViewModel>()
            .AddTransient<TabViewContainerViewModel>()
            .BuildServiceProvider(new ServiceProviderOptions { ValidateScopes = true });
        var property = typeof(AppViewModel).GetProperty(nameof(AppViewModel.AppServiceProvider))!;
        property.SetValue(App.AppViewModel, overrideProvider);
        return new ServiceOverrideScope(property, originalProvider, overrideProvider);
    }

    private sealed class ServiceOverrideScope(
        PropertyInfo property,
        ServiceProvider originalProvider,
        ServiceProvider overrideProvider) : IDisposable
    {
        public void Dispose()
        {
            property.SetValue(App.AppViewModel, originalProvider);
            overrideProvider.Dispose();
        }
    }

    private sealed class FakePixevalMcpService : IPixevalMcpService
    {
        public int StartCallCount { get; private set; }
        public int ApplySettingsCallCount { get; private set; }
        public Exception? ExceptionToThrow { get; set; }
        public Uri? Endpoint => null;

        public Task StartAsync(CancellationToken token = default)
        {
            StartCallCount++;
            return Task.CompletedTask;
        }

        public Task ApplySettingsAsync(CancellationToken token = default)
        {
            ApplySettingsCallCount++;
            return ExceptionToThrow is { } exception
                ? Task.FromException(exception)
                : Task.CompletedTask;
        }

        public ValueTask DisposeAsync() => ValueTask.CompletedTask;
    }

    private sealed class TestStaticImageFormatProvider : IStaticImageFormatProviderExtension
    {
        public string GetFormatExtension() => ".tstimg";
        public string GetFormatDescription() => "Test Static Image (.tstimg)";
        public void FormatImage(ITaskCompletionSource task, IStream input, string destinationPath) => task.SetCompleted();
        public void OnExtensionLoaded() { }
        public void OnExtensionUnloaded() { }
    }

    private sealed class TestAnimatedImageFormatProvider : IAnimatedImageFormatProviderExtension
    {
        public string GetFormatExtension() => ".tstugo";
        public string GetFormatDescription() => "Test Animated Image (.tstugo)";
        public void FormatImage(ITaskCompletionSource task, IStream[] imagesKeys, int[] imagesValues, string destinationPath, int imagesCount) => task.SetCompleted();
        public void OnExtensionLoaded() { }
        public void OnExtensionUnloaded() { }
    }

    private sealed class TestNovelFormatProvider : INovelFormatProviderExtension
    {
        public string GetFormatExtension() => ".tstnov";
        public string GetFormatDescription() => "Test Novel (.tstnov)";
        public void FormatNovel(ITaskCompletionSource task, string input, string destination, string[] keys, IStream[] values, int count) => task.SetCompleted();
        public void OnExtensionLoaded() { }
        public void OnExtensionUnloaded() { }
    }

    private sealed class TestFormatExtensionHost(params IExtension[] extensions) : IExtensionsHost
    {
        public string GetExtensionName() => "Download Formats Test Host";
        public string GetAuthorName() => "Pixeval Tests";
        public string GetExtensionLink() => "";
        public string GetHelpLink() => "";
        public string GetDescription() => "Test format providers";
        public string GetSdkVersion() => ExtensionService.CurrentVersion;
        public string GetVersion() => "1.0.0";
        public IExtension[] GetExtensions(out int returnCount) { returnCount = extensions.Length; return extensions; }
        public byte[]? GetIcon(out int returnCount) { returnCount = 0; return null; }
        public void Initialize(string cultureName, string tempDirectory, string extensionDirectory, ILogger logger) { }
    }
}
