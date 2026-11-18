using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Text.Json;
using System.Threading.Tasks;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using CommunityToolkit.Avalonia.Controls;
using Material3Expressive.Components;
using Material3Expressive.Tokens;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Common.Logging;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Download;
using Pixeval.Localization;
using Pixeval.Maho;
using Pixeval.Mako;
using Pixeval.Pixiv;
using Pixeval.Services.Core;
using Pixeval.Services.Network;
using Pixeval.Services.Update;
using Pixeval.Update;
using Pixeval.ViewModels.Settings;
using Pixeval.Views.Settings;
using Pixeval.Views.Shell;
using static Pixeval.Tests.Ui.NovelReaderValidation;
using DnsResolver = Pixeval.Maho.DnsResolver;
using InfoBar = Pixeval.Controls.InfoBar;
using WrapPanel = Avalonia.Controls.WrapPanel;

namespace Pixeval.Tests.Ui;

[TestClass]
[DoNotParallelize]
[TestCategory("UI")]
public sealed class SettingsNetworkGroupTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public Task NetworkSubViewLayoutM3ETokensContrastAndAccessibilityAcrossThemesAndWidths() =>
        UiTestSession.RunAsync(TestContext, async _sessionDir =>
        {
            Color? lightSurface = null;
            Color? darkSurface = null;
            Color? lightForeground = null;
            Color? darkForeground = null;

            foreach (var theme in new[] { ThemeVariant.Light, ThemeVariant.Dark })
                foreach (var width in new[] { 360, 1000 })
                {
                    var (settingsPage, vm, subView, host, window) = await OpenNetworkSubViewAsync(theme, width);
                    try
                    {
                        foreach (var expander in subView.GetVisualDescendants().OfType<SettingsExpander>())
                            expander.IsExpanded = true;
                        await RenderAsync(window);

                        var pixivExpander = FindExpander(subView, nameof(NetworkSettingsGroup.PixivDomainFronting));
                        var gitHubExpander = FindExpander(subView, nameof(NetworkSettingsGroup.GitHubDomainFronting));
                        var pixivInputs = pixivExpander.GetVisualDescendants().OfType<IPListInput>().ToArray();
                        var gitHubInputs = gitHubExpander.GetVisualDescendants().OfType<IPListInput>().ToArray();
                        Assert.HasCount(6, pixivInputs, $"Expected 6 Pixiv IPListInput controls ({theme.Key}-{width}).");
                        Assert.HasCount(6, gitHubInputs, $"Expected 6 GitHub IPListInput controls ({theme.Key}-{width}).");

                        if (width is 1000)
                        {
                            AssertWrapPanelWrapsSideBySide(pixivInputs, $"Pixiv WrapPanel ({theme.Key}-{width})");
                            AssertWrapPanelWrapsSideBySide(gitHubInputs, $"GitHub WrapPanel ({theme.Key}-{width})");
                        }

                        var firstPixiv = pixivInputs[0];
                        var itemText = firstPixiv.GetVisualDescendants().OfType<ItemsControl>().Single()
                            .GetVisualDescendants().OfType<TextBlock>().First();
                        var itemBorder = itemText.FindAncestorOfType<Border>()!;
                        var addButton = firstPixiv.FindControl<IconButton>("AddButton")!;
                        var removeButton = itemBorder.GetVisualDescendants().OfType<IconButton>().Single();

                        var surfaceColor = GetBrushColor(itemBorder.Background);
                        var foregroundColor = GetBrushColor(itemText.Foreground);
                        Assert.IsTrue(itemBorder.TryFindResource(MaterialTokens.Sys.Color.SurfaceContainer, theme, out var surfaceToken));
                        Assert.IsTrue(itemText.TryFindResource(MaterialTokens.Sys.Color.OnSurface, theme, out var onSurfaceToken));
                        Assert.AreEqual((Color) surfaceToken!, surfaceColor);
                        Assert.AreEqual((Color) onSurfaceToken!, foregroundColor);
                        Assert.AreEqual(14, itemText.FontSize);
                        Assert.AreEqual(20, itemText.LineHeight);
                        Assert.IsTrue(Contrast(itemText.Foreground, itemBorder.Background) >= 4.5,
                            $"IP item foreground/background contrast must be >= 4.5 ({theme.Key}-{width}).");

                        if (theme == ThemeVariant.Light)
                        {
                            lightSurface = surfaceColor;
                            lightForeground = foregroundColor;
                        }
                        else
                        {
                            darkSurface = surfaceColor;
                            darkForeground = foregroundColor;
                        }

                        Assert.IsTrue(removeButton.Bounds.Height is >= 32 and <= 40,
                            $"Remove IconButton height must remain compact 32-40 DIP, actual={removeButton.Bounds.Height}.");
                        Assert.IsFalse(string.IsNullOrWhiteSpace(AutomationProperties.GetName(addButton)));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(ToolTip.GetTip(addButton)?.ToString()));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(AutomationProperties.GetName(removeButton)));
                        Assert.IsFalse(string.IsNullOrWhiteSpace(ToolTip.GetTip(removeButton)?.ToString()));
                        StringAssert.Contains(AutomationProperties.GetName(removeButton), itemText.Text);

                        foreach (var input in pixivInputs.Concat(gitHubInputs))
                        {
                            var parentCard = input.FindAncestorOfType<SettingsCard>()
                                ?? throw new AssertFailedException("IPListInput must sit inside a SettingsCard.");
                            input.BringIntoView();
                            window.UpdateLayout();
                            Dispatcher.UIThread.RunJobs();
                            AssertWithinWindow(window, input, $"IPListInput ({theme.Key}-{width})");
                            AssertWithinContainer(parentCard, input, $"IPListInput in SettingsCard ({theme.Key}-{width})");
                        }

                        if (width is 360)
                        {
                            // Stress narrow 360 DIP layout with both error InfoBars visible and a long IPv6 address.
                            var parentCard = firstPixiv.FindAncestorOfType<SettingsCard>()!;
                            await TypeIntoIPBoxAsync(window, firstPixiv, "2001:0db8:85a3:0000:0000:8a2e:0370:7334");
                            await ActivateButtonAsync(window, addButton);
                            await ActivateButtonAsync(window, addButton);
                            var duplicateBar = firstPixiv.FindControl<InfoBar>("DuplicatesInfoBar")!;
                            Assert.IsTrue(duplicateBar.IsVisible);
                            AssertWithinWindow(window, duplicateBar, $"DuplicatesInfoBar ({theme.Key}-{width})");
                            AssertWithinContainer(parentCard, duplicateBar, $"DuplicatesInfoBar in SettingsCard ({theme.Key}-{width})");
                            await TypeIntoIPBoxAsync(window, firstPixiv, "2001:0db8:85a3:0000:0000:8a2e:0370:invalid");
                            await ActivateButtonAsync(window, addButton);
                            AssertWithinWindow(window, firstPixiv, $"Stressed IPListInput ({theme.Key}-{width})");
                            AssertWithinContainer(parentCard, firstPixiv, $"Stressed IPListInput in SettingsCard ({theme.Key}-{width})");
                            var invalidBar = firstPixiv.FindControl<InfoBar>("InvalidFormatInfoBar")!;
                            Assert.IsTrue(invalidBar.IsVisible);
                            AssertWithinWindow(window, invalidBar, $"InvalidFormatInfoBar ({theme.Key}-{width})");
                            AssertWithinContainer(parentCard, invalidBar, $"InvalidFormatInfoBar in SettingsCard ({theme.Key}-{width})");
                        }

                        foreach (var control in subView.GetVisualDescendants().OfType<Control>()
                                     .Where(static c => c is TextBox or ComboBox or NumericUpDown or ToggleSwitch or IPBox or Button or InfoBar or SettingsCard
                                                        && c.IsEffectivelyVisible))
                        {
                            control.BringIntoView();
                            window.UpdateLayout();
                            Dispatcher.UIThread.RunJobs();
                            AssertWithinWindow(window, control, $"Network control {control.GetType().Name} ({theme.Key}-{width})");
                        }

                        using var frame = window.CaptureRenderedFrame();
                        Assert.IsNotNull(frame);
                        Assert.AreSame(settingsPage, host.Shell.SelectedPage);
                        Assert.IsTrue(vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivAppApiNameResolver.Count > 0);
                    }
                    finally
                    {
                        window.Close();
                    }
                }

            Assert.IsNotNull(lightSurface);
            Assert.IsNotNull(darkSurface);
            Assert.IsNotNull(lightForeground);
            Assert.IsNotNull(darkForeground);
            Assert.AreNotEqual(lightSurface.Value, darkSurface.Value);
            Assert.AreNotEqual(lightForeground.Value, darkForeground.Value);
        });

    [TestMethod]
    public Task ApiRequestCooldownProxyMirrorHostAndWebCookieUpdateMakoConfigurationLive() =>
        UiTestSession.RunAsync(TestContext, _sessionDir => RunWithSpyNetworkRuntimeAsync(async spy =>
        {
            var (_, vm, subView, _, window) = await OpenNetworkSubViewAsync(ThemeVariant.Light, 1000);
            try
            {
                // 1) ApiRequestCooldown (0..5000, step 100)
                var cooldownCard = FindCard(subView, nameof(NetworkSettingsGroup.ApiRequestCooldown));
                var cooldownInput = cooldownCard.GetVisualDescendants().OfType<NumericUpDown>().Single();
                Assert.AreEqual(0m, cooldownInput.Minimum);
                Assert.AreEqual(5000m, cooldownInput.Maximum);
                Assert.AreEqual(100m, cooldownInput.Increment);
                Assert.AreEqual(700m, cooldownInput.Value);

                var cooldownEditor = cooldownInput.GetVisualDescendants().OfType<TextBox>().First();
                cooldownEditor.BringIntoView();
                await RenderAsync(window);
                Assert.IsTrue(cooldownEditor.Focus(NavigationMethod.Tab));
                var updatesBeforeCooldown = spy.UpdateNetworkOptionsCalls;
                Press(window, Key.Up, PhysicalKey.ArrowUp);
                await RenderAsync(window);
                Assert.AreEqual(800, vm.AppSettings.NetworkSettings.ApiRequestCooldown);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeCooldown);
                Assert.AreEqual(800ul, spy.LastMakoConfiguration?.CooldownMs);

                updatesBeforeCooldown = spy.UpdateNetworkOptionsCalls;
                await CommitNumericTextAsync(window, cooldownInput, 0);
                Assert.AreEqual(0, vm.AppSettings.NetworkSettings.ApiRequestCooldown);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeCooldown);
                Assert.AreEqual(0ul, spy.LastMakoConfiguration?.CooldownMs);

                updatesBeforeCooldown = spy.UpdateNetworkOptionsCalls;
                await CommitNumericTextAsync(window, cooldownInput, 5000);
                Assert.AreEqual(5000, vm.AppSettings.NetworkSettings.ApiRequestCooldown);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeCooldown);
                Assert.AreEqual(5000ul, spy.LastMakoConfiguration?.CooldownMs);

                // 2) ProxySettings (System, None, Custom HTTP/SOCKS, invalid resilience)
                var proxyExpander = FindExpander(subView, nameof(NetworkSettingsGroup.ProxySettings));
                proxyExpander.IsExpanded = true;
                await RenderAsync(window);

                var proxyTypeCombo = proxyExpander.GetVisualDescendants().OfType<EnumComboBox>().Single();
                var proxyCard = FindCard(proxyExpander, nameof(ProxySettings.Proxy));
                var proxyTextBox = proxyCard.GetVisualDescendants().OfType<TextBox>().Single();

                var updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                SelectEnumComboItem(proxyTypeCombo, ProxyType.None);
                await RenderAsync(window);
                Assert.AreEqual(ProxyType.None, vm.AppSettings.NetworkSettings.ProxySettings.ProxyType);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);
                Assert.AreEqual("", ProxyHelper.ToMakoProxy(ProxyType.None, vm.AppSettings.NetworkSettings.ProxySettings.Proxy));
                Assert.IsNull(ProxyHelper.GetEffectiveProxyUrl(vm.AppSettings.NetworkSettings));
                Assert.IsNull(spy.LastMakoConfiguration?.ProxyUrl);
                Assert.IsNull(spy.LastDownloadNetworkOptions?.ProxyUrl);

                updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                SelectEnumComboItem(proxyTypeCombo, ProxyType.System);
                await RenderAsync(window);
                Assert.AreEqual(ProxyType.System, vm.AppSettings.NetworkSettings.ProxySettings.ProxyType);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);
                Assert.IsNull(ProxyHelper.ToMakoProxy(ProxyType.System, vm.AppSettings.NetworkSettings.ProxySettings.Proxy));
                var systemProxyUrl = ProxyHelper.GetEffectiveProxyUrl(vm.AppSettings.NetworkSettings);
                Assert.AreEqual(systemProxyUrl, spy.LastMakoConfiguration?.ProxyUrl);
                Assert.AreEqual(systemProxyUrl, spy.LastDownloadNetworkOptions?.ProxyUrl);

                updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                SelectEnumComboItem(proxyTypeCombo, ProxyType.Custom);
                await RenderAsync(window);
                Assert.AreEqual(ProxyType.Custom, vm.AppSettings.NetworkSettings.ProxySettings.ProxyType);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);

                updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                await TypeIntoTextBoxAsync(window, proxyTextBox, "127.0.0.1:8888");
                Assert.AreEqual("127.0.0.1:8888", vm.AppSettings.NetworkSettings.ProxySettings.Proxy);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);
                Assert.AreEqual("http://127.0.0.1:8888", ProxyHelper.ToMakoProxy(ProxyType.Custom, vm.AppSettings.NetworkSettings.ProxySettings.Proxy));
                Assert.AreEqual("http://127.0.0.1:8888", ProxyHelper.GetEffectiveProxyUrl(vm.AppSettings.NetworkSettings));
                Assert.AreEqual("http://127.0.0.1:8888", spy.LastMakoConfiguration?.ProxyUrl);
                Assert.AreEqual("http://127.0.0.1:8888", spy.LastDownloadNetworkOptions?.ProxyUrl);

                updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                await TypeIntoTextBoxAsync(window, proxyTextBox, "socks5://127.0.0.1:1080");
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);
                Assert.AreEqual("socks5://127.0.0.1:1080", ProxyHelper.ToMakoProxy(ProxyType.Custom, vm.AppSettings.NetworkSettings.ProxySettings.Proxy));
                Assert.AreEqual("socks5://127.0.0.1:1080", ProxyHelper.GetEffectiveProxyUrl(vm.AppSettings.NetworkSettings));
                Assert.AreEqual("socks5://127.0.0.1:1080", spy.LastMakoConfiguration?.ProxyUrl);
                Assert.AreEqual("socks5://127.0.0.1:1080", spy.LastDownloadNetworkOptions?.ProxyUrl);

                foreach (var invalidProxy in new[] { "://bad-proxy", "http://[invalid", "   " })
                {
                    updatesBeforeProxy = spy.UpdateNetworkOptionsCalls;
                    await TypeIntoTextBoxAsync(window, proxyTextBox, invalidProxy);
                    Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeProxy);
                    Assert.AreEqual("", ProxyHelper.ToMakoProxy(ProxyType.Custom, vm.AppSettings.NetworkSettings.ProxySettings.Proxy));
                    Assert.IsNull(ProxyHelper.GetEffectiveProxyUrl(vm.AppSettings.NetworkSettings));
                    Assert.IsNull(spy.LastMakoConfiguration?.ProxyUrl);
                    Assert.IsNull(spy.LastDownloadNetworkOptions?.ProxyUrl);
                    using var githubClient = GithubClient.CreateFromSettings(vm.AppSettings.NetworkSettings);
                    Assert.IsNotNull(githubClient);
                }

                // 3) MirrorHost & WebCookie (dummy fixture-cookie=1 only)
                var mirrorCard = FindCard(subView, nameof(NetworkSettingsGroup.MirrorHost));
                var mirrorTextBox = mirrorCard.GetVisualDescendants().OfType<TextBox>().Single();
                await TypeIntoTextBoxAsync(window, mirrorTextBox, "i.pixiv.re");
                Assert.AreEqual("i.pixiv.re", vm.AppSettings.NetworkSettings.MirrorHost);
                Assert.AreEqual("i.pixiv.re", vm.AppSettings.ToMakoConfiguration().MirrorHost);

                var cookieCard = FindCard(subView, nameof(NetworkSettingsGroup.WebCookie));
                var cookieTextBox = cookieCard.GetVisualDescendants().OfType<TextBox>().Single();
                await TypeIntoTextBoxAsync(window, cookieTextBox, "fixture-cookie=1");
                Assert.AreEqual("fixture-cookie=1", vm.AppSettings.NetworkSettings.WebCookie);
                Assert.AreEqual("fixture-cookie=1", vm.AppSettings.ToMakoConfiguration().WebCookie);

                App.AppViewModel.MakoClient.UpdateConfiguration(vm.AppSettings.ToMakoConfiguration());
            }
            finally
            {
                window.Close();
            }
        }));

    [TestMethod]
    public Task PixivAndGitHubDomainFrontingResolversAndValidationWorkAcrossAllTwelveResolvers() =>
        UiTestSession.RunAsync(TestContext, _sessionDir => RunWithSpyNetworkRuntimeAsync(async spy =>
        {
            var (_, vm, subView, _, window) = await OpenNetworkSubViewAsync(ThemeVariant.Light, 1000);
            try
            {
                // 1) PixivDomainFronting
                var pixivExpander = FindExpander(subView, nameof(NetworkSettingsGroup.PixivDomainFronting));
                pixivExpander.IsExpanded = true;
                await RenderAsync(window);

                var pixivToggle = pixivExpander.GetVisualDescendants().OfType<ToggleSwitch>().First();
                var pixivInputs = pixivExpander.GetVisualDescendants().OfType<IPListInput>().ToArray();
                Assert.HasCount(6, pixivInputs);
                Assert.IsTrue(vm.AppSettings.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                Assert.IsTrue(vm.AppSettings.ToMakoConfiguration().DomainFrontingEnabled);
                Assert.IsTrue(pixivInputs.All(static input => input.IsEffectivelyEnabled));

                var hooksBeforeToggle = spy.AttachNameResolverHooksCalls;
                var updatesBeforeToggle = spy.UpdateNetworkOptionsCalls;
                await ActivateToggleAsync(window, pixivToggle);
                Assert.IsFalse(vm.AppSettings.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                Assert.IsFalse(spy.LastMakoConfiguration?.DomainFrontingEnabled);
                Assert.AreEqual(hooksBeforeToggle + 1, spy.AttachNameResolverHooksCalls);
                Assert.AreEqual(updatesBeforeToggle + 1, spy.UpdateNetworkOptionsCalls);
                Assert.IsTrue(pixivInputs.All(static input => !input.IsEffectivelyEnabled));

                await ActivateToggleAsync(window, pixivToggle);
                Assert.IsTrue(vm.AppSettings.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                Assert.IsTrue(spy.LastMakoConfiguration?.DomainFrontingEnabled);
                Assert.AreEqual(hooksBeforeToggle + 2, spy.AttachNameResolverHooksCalls);
                Assert.AreEqual(updatesBeforeToggle + 2, spy.UpdateNetworkOptionsCalls);
                Assert.IsTrue(pixivInputs.All(static input => input.IsEffectivelyEnabled));

                var typeCard = FindCard(pixivExpander, nameof(PixivDomainFrontingSettings.PixivDomainFrontingType));
                var typeCombo = typeCard.GetVisualDescendants().OfType<EnumComboBox>().Single();
                Assert.AreEqual(DomainFrontingType.Fragmentation, typeCombo.SelectedEnum);
                Assert.AreEqual(DomainFrontingType.Fragmentation, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivDomainFrontingType);
                var typeEntry = (ISingleValueSettingsEntry<object>) typeCard.DataContext!;
                typeEntry.Value = (DomainFrontingType) 99;
                Assert.AreEqual((DomainFrontingType) 99, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivDomainFrontingType);
                typeEntry.Value = DomainFrontingType.Fragmentation;
                await RenderAsync(window);
                Assert.AreEqual(DomainFrontingType.Fragmentation, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivDomainFrontingType);
                Assert.AreEqual(DomainFrontingType.Fragmentation, typeCombo.SelectedEnum);

                var pixivResolvers = new (string Placeholder, ObservableCollection<string> Collection)[]
                {
                    (MakoHttpOptions.AppApiHost, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivAppApiNameResolver),
                    (MakoHttpOptions.ImageHost, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivImageNameResolver),
                    (MakoHttpOptions.ImageHost2, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivImageNameResolver2),
                    (MakoHttpOptions.OAuthHost, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivOAuthNameResolver),
                    (MakoHttpOptions.AccountHost, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivAccountNameResolver),
                    (MakoHttpOptions.WebApiHost, vm.AppSettings.NetworkSettings.PixivDomainFronting.PixivWebApiNameResolver)
                };

                for (var index = 0; index < pixivResolvers.Length; index++)
                {
                    var (placeholder, collection) = pixivResolvers[index];
                    var input = pixivInputs.Single(candidate => ((ISingleValueSettingsEntry<ObservableCollection<string>>) candidate.DataContext!).Placeholder == placeholder);
                    await VerifyIPListInputValidationAndCollectionAsync(window, input, collection, index,
                        verifyAddedIp: normalizedV6 =>
                        {
                            var makoConfig = vm.AppSettings.ToMakoConfiguration();
                            Assert.IsTrue(makoConfig.HostIps.TryGetValue(placeholder, out var hostIps));
                            CollectionAssert.Contains(hostIps, normalizedV6);
                            if (placeholder is MakoHttpOptions.ImageHost or MakoHttpOptions.ImageHost2)
                            {
                                var downloadOptions = DownloadManager.GetEffectiveNetworkOptions(vm.AppSettings.NetworkSettings);
                                Assert.IsTrue(downloadOptions.StaticDomainIps.TryGetValue(placeholder, out var downloadIps));
                                CollectionAssert.Contains(downloadIps, normalizedV6);
                            }
                        });
                }

                // Verify DataContext change clears stale duplicate state.
                var firstInput = pixivInputs[0];
                var firstEntry = (ISingleValueSettingsEntry<ObservableCollection<string>>) firstInput.DataContext!;
                var secondEntry = (ISingleValueSettingsEntry<ObservableCollection<string>>) pixivInputs[1].DataContext!;
                var duplicateBar = firstInput.FindControl<InfoBar>("DuplicatesInfoBar")!;
                var addButton = firstInput.FindControl<IconButton>("AddButton")!;
                await TypeIntoIPBoxAsync(window, firstInput, firstEntry.Value[0]);
                await ActivateButtonAsync(window, addButton);
                Assert.IsTrue(duplicateBar.IsVisible);
                firstInput.Entry = secondEntry;
                await RenderAsync(window);
                Assert.IsFalse(duplicateBar.IsVisible, "Changing DataContext must clear DuplicatesInfoBar.");
                firstInput.Entry = firstEntry;
                await RenderAsync(window);

                // 2) GitHubDomainFronting
                var gitHubExpander = FindExpander(subView, nameof(NetworkSettingsGroup.GitHubDomainFronting));
                gitHubExpander.IsExpanded = true;
                await RenderAsync(window);

                var gitHubToggle = gitHubExpander.GetVisualDescendants().OfType<ToggleSwitch>().First();
                var gitHubInputs = gitHubExpander.GetVisualDescendants().OfType<IPListInput>().ToArray();
                Assert.HasCount(6, gitHubInputs);
                Assert.IsTrue(gitHubInputs.All(static input => input.IsEffectivelyEnabled));

                await ActivateToggleAsync(window, gitHubToggle);
                Assert.IsFalse(vm.AppSettings.NetworkSettings.GitHubDomainFronting.EnableGitHubDomainFronting);
                Assert.IsTrue(gitHubInputs.All(static input => !input.IsEffectivelyEnabled));

                await ActivateToggleAsync(window, gitHubToggle);
                Assert.IsTrue(vm.AppSettings.NetworkSettings.GitHubDomainFronting.EnableGitHubDomainFronting);
                Assert.IsTrue(gitHubInputs.All(static input => input.IsEffectivelyEnabled));

                var gitHubResolvers = new (string Placeholder, string ProbeHost, ObservableCollection<string> Collection)[]
                {
                    (GitHubHttpOptions.Host, GitHubHttpOptions.Host, vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubNameResolver),
                    (GitHubHttpOptions.ApiHost, GitHubHttpOptions.ApiHost, vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubApiNameResolver),
                    (GitHubHttpOptions.AvatarHost, GitHubHttpOptions.AvatarHost, vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubAvatarNameResolver),
                    (GitHubHttpOptions.UserContentHost, "raw.githubusercontent.com", vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubUserContentNameResolver),
                    (GitHubHttpOptions.AssetsHost, GitHubHttpOptions.AssetsHost, vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubAssetsNameResolver),
                    (GitHubHttpOptions.CodeloadHost, GitHubHttpOptions.CodeloadHost, vm.AppSettings.NetworkSettings.GitHubDomainFronting.GitHubCodeloadNameResolver)
                };

                for (var index = 0; index < gitHubResolvers.Length; index++)
                {
                    var (placeholder, probeHost, collection) = gitHubResolvers[index];
                    var input = gitHubInputs.Single(candidate => ((ISingleValueSettingsEntry<ObservableCollection<string>>) candidate.DataContext!).Placeholder == placeholder);
                    var addedV4 = $"198.51.100.{100 + index}";
                    await VerifyIPListInputValidationAndCollectionAsync(window, input, collection, 20 + index,
                        verifyAddedIp: normalizedV6 =>
                        {
                            Assert.IsTrue(GitHubHttpOptions.IsGitHubHost(probeHost));
                            using var resolver = new DnsResolver();
                            resolver.SetMapping(placeholder, [.. collection]);
                            var addresses = resolver.GetMapping(placeholder);
                            CollectionAssert.Contains(addresses, IPAddress.Parse(normalizedV6).ToString());
                            using var githubClient = GithubClient.CreateFromSettings(vm.AppSettings.NetworkSettings);
                            Assert.IsNotNull(githubClient);
                        },
                        addedV4Override: addedV4);
                }
            }
            finally
            {
                window.Close();
            }
        }));

    [TestMethod]
    public Task NetworkSettingsRoundTripThroughYamlAndRecoverDefaultsViaLocalValueReset() =>
        UiTestSession.RunAsync(TestContext, sessionDir => RunWithSpyNetworkRuntimeAsync(async spy =>
        {
            var logger = App.AppViewModel.AppServiceProvider.GetRequiredService<FileLogger>();
            var (settingsPage, vm, subView, host, window) = await OpenNetworkSubViewAsync(ThemeVariant.Light, 1000);
            try
            {
                var pixivExpander = FindExpander(subView, nameof(NetworkSettingsGroup.PixivDomainFronting));
                var gitHubExpander = FindExpander(subView, nameof(NetworkSettingsGroup.GitHubDomainFronting));
                var proxyExpander = FindExpander(subView, nameof(NetworkSettingsGroup.ProxySettings));
                pixivExpander.IsExpanded = true;
                gitHubExpander.IsExpanded = true;
                proxyExpander.IsExpanded = true;
                await RenderAsync(window);

                var cooldownInput = FindCard(subView, nameof(NetworkSettingsGroup.ApiRequestCooldown))
                    .GetVisualDescendants().OfType<NumericUpDown>().Single();
                await CommitNumericTextAsync(window, cooldownInput, 1500);

                var pixivInput = pixivExpander.GetVisualDescendants().OfType<IPListInput>().First();
                await TypeIntoIPBoxAsync(window, pixivInput, "198.51.100.42");
                await ActivateButtonAsync(window, pixivInput.FindControl<IconButton>("AddButton")!);
                await ActivateToggleAsync(window, pixivExpander.GetVisualDescendants().OfType<ToggleSwitch>().First());

                var gitHubInput = gitHubExpander.GetVisualDescendants().OfType<IPListInput>().First();
                await TypeIntoIPBoxAsync(window, gitHubInput, "2001:0db8::42");
                await ActivateButtonAsync(window, gitHubInput.FindControl<IconButton>("AddButton")!);
                await ActivateToggleAsync(window, gitHubExpander.GetVisualDescendants().OfType<ToggleSwitch>().First());

                var proxyCombo = proxyExpander.GetVisualDescendants().OfType<EnumComboBox>().Single();
                var proxyBox = FindCard(proxyExpander, nameof(ProxySettings.Proxy)).GetVisualDescendants().OfType<TextBox>().Single();
                SelectEnumComboItem(proxyCombo, ProxyType.Custom);
                await RenderAsync(window);
                await TypeIntoTextBoxAsync(window, proxyBox, "http://127.0.0.1:9999");

                var mirrorBox = FindCard(subView, nameof(NetworkSettingsGroup.MirrorHost)).GetVisualDescendants().OfType<TextBox>().Single();
                await TypeIntoTextBoxAsync(window, mirrorBox, "mirror.example.invalid");

                var cookieBox = FindCard(subView, nameof(NetworkSettingsGroup.WebCookie)).GetVisualDescendants().OfType<TextBox>().Single();
                await TypeIntoTextBoxAsync(window, cookieBox, "fixture-cookie=1");

                // Unload SettingsPage via real tab close so SettingsPage.OnUnloaded persists YAML.
                host.Shell.ClosePage(settingsPage);
                await RenderAsync(window);

                var reloadedAfterClose = AppInfo.LoadAppSettings(logger)!;
                Assert.AreEqual(1500, reloadedAfterClose.NetworkSettings.ApiRequestCooldown);
                Assert.IsFalse(reloadedAfterClose.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                CollectionAssert.Contains(reloadedAfterClose.NetworkSettings.PixivDomainFronting.PixivAppApiNameResolver, "198.51.100.42");
                Assert.IsFalse(reloadedAfterClose.NetworkSettings.GitHubDomainFronting.EnableGitHubDomainFronting);
                CollectionAssert.Contains(reloadedAfterClose.NetworkSettings.GitHubDomainFronting.GitHubNameResolver, "2001:db8::42");
                Assert.AreEqual(ProxyType.Custom, reloadedAfterClose.NetworkSettings.ProxySettings.ProxyType);
                Assert.AreEqual("http://127.0.0.1:9999", reloadedAfterClose.NetworkSettings.ProxySettings.Proxy);
                Assert.AreEqual("mirror.example.invalid", reloadedAfterClose.NetworkSettings.MirrorHost);
                Assert.AreEqual("fixture-cookie=1", reloadedAfterClose.NetworkSettings.WebCookie);

                // Verify explicit SaveAppSettings/LoadAppSettings and JSON config save/reload round-trips.
                vm.AppSettings.NetworkSettings.ApiRequestCooldown = 2100;
                AppInfo.SaveAppSettings(vm.AppSettings);
                var reloadedExplicit = AppInfo.LoadAppSettings(logger)!;
                Assert.AreEqual(2100, reloadedExplicit.NetworkSettings.ApiRequestCooldown);

                var jsonPath = Path.Combine(sessionDir, "network-settings.json");
                var jsonText = JsonSerializer.Serialize(reloadedExplicit, SettingsSerializerContext.Default.AppSettings);
                await File.WriteAllTextAsync(jsonPath, jsonText);
                var reloadedJson = JsonSerializer.Deserialize(
                    await File.ReadAllTextAsync(jsonPath),
                    SettingsSerializerContext.Default.AppSettings)!;
                Assert.AreEqual(2100, reloadedJson.NetworkSettings.ApiRequestCooldown);
                Assert.IsFalse(reloadedJson.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                CollectionAssert.Contains(reloadedJson.NetworkSettings.PixivDomainFronting.PixivAppApiNameResolver, "198.51.100.42");
                Assert.IsFalse(reloadedJson.NetworkSettings.GitHubDomainFronting.EnableGitHubDomainFronting);
                CollectionAssert.Contains(reloadedJson.NetworkSettings.GitHubDomainFronting.GitHubNameResolver, "2001:db8::42");
                Assert.AreEqual(ProxyType.Custom, reloadedJson.NetworkSettings.ProxySettings.ProxyType);
                Assert.AreEqual("http://127.0.0.1:9999", reloadedJson.NetworkSettings.ProxySettings.Proxy);
                Assert.AreEqual("mirror.example.invalid", reloadedJson.NetworkSettings.MirrorHost);
                Assert.AreEqual("fixture-cookie=1", reloadedJson.NetworkSettings.WebCookie);

                // Reopen SettingsPage -> Network and verify LocalValueReset restores defaults and clears duplicate banner.
                var reopenedPage = UiTestSession.Create<SettingsPage>();
                host.Shell.NavigateTo(reopenedPage);
                await RenderAsync(window);
                var reopenedMain = (SettingsMainView) reopenedPage.CurrentPage!;
                var reopenedVm = (SettingsPageViewModel) reopenedPage.DataContext!;
                var networkGroup = reopenedVm.LocalGroups.Single(static g => g.Token == nameof(AppSettings.NetworkSettings));
                var networkCard = reopenedMain.GetVisualDescendants().OfType<SettingsCard>()
                    .Single(candidate => ReferenceEquals(candidate.DataContext, networkGroup));
                networkCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, networkCard));
                await UntilAsync(() => reopenedPage.CurrentPage is SettingsSubView);
                await RenderAsync(window);

                var reopenedSubView = (SettingsSubView) reopenedPage.CurrentPage!;
                var reopenedPixiv = FindExpander(reopenedSubView, nameof(NetworkSettingsGroup.PixivDomainFronting));
                reopenedPixiv.IsExpanded = true;
                await RenderAsync(window);

                var reopenedIpInput = reopenedPixiv.GetVisualDescendants().OfType<IPListInput>().First();
                var reopenedPixivToggle = reopenedPixiv.GetVisualDescendants().OfType<ToggleSwitch>().First();
                Assert.IsFalse(reopenedVm.AppSettings.NetworkSettings.PixivDomainFronting.EnablePixivDomainFronting);
                Assert.IsFalse(reopenedIpInput.IsEffectivelyEnabled);
                await ActivateToggleAsync(window, reopenedPixivToggle);
                Assert.IsTrue(reopenedIpInput.IsEffectivelyEnabled);

                await TypeIntoIPBoxAsync(window, reopenedIpInput, "198.51.100.42");
                await ActivateButtonAsync(window, reopenedIpInput.FindControl<IconButton>("AddButton")!);
                var duplicateBar = reopenedIpInput.FindControl<InfoBar>("DuplicatesInfoBar")!;
                Assert.IsTrue(duplicateBar.IsVisible);
                await ActivateToggleAsync(window, reopenedPixivToggle);

                var hooksBeforeReset = spy.AttachNameResolverHooksCalls;
                var updatesBeforeReset = spy.UpdateNetworkOptionsCalls;
                var defaults = new AppSettings();
                foreach (var entry in networkGroup)
                    entry.LocalValueReset(defaults);
                await RenderAsync(window);

                Assert.IsFalse(duplicateBar.IsVisible, "LocalValueReset replacing the IP collection must clear DuplicatesInfoBar.");
                var resetNet = reopenedVm.AppSettings.NetworkSettings;
                var defaultNet = defaults.NetworkSettings;
                Assert.AreEqual(defaultNet.ApiRequestCooldown, resetNet.ApiRequestCooldown);
                Assert.AreEqual(defaultNet.MirrorHost, resetNet.MirrorHost);
                Assert.AreEqual(defaultNet.WebCookie, resetNet.WebCookie);
                Assert.AreEqual(defaultNet.ProxySettings, resetNet.ProxySettings);
                Assert.AreEqual(defaultNet.PixivDomainFronting.EnablePixivDomainFronting, resetNet.PixivDomainFronting.EnablePixivDomainFronting);
                Assert.AreEqual(defaultNet.PixivDomainFronting.PixivDomainFrontingType, resetNet.PixivDomainFronting.PixivDomainFrontingType);
                CollectionAssert.AreEqual(defaultNet.PixivDomainFronting.PixivAppApiNameResolver, resetNet.PixivDomainFronting.PixivAppApiNameResolver);
                Assert.AreEqual(defaultNet.GitHubDomainFronting.EnableGitHubDomainFronting, resetNet.GitHubDomainFronting.EnableGitHubDomainFronting);
                CollectionAssert.AreEqual(defaultNet.GitHubDomainFronting.GitHubNameResolver, resetNet.GitHubDomainFronting.GitHubNameResolver);

                Assert.IsTrue(spy.AttachNameResolverHooksCalls > hooksBeforeReset);
                Assert.IsTrue(spy.UpdateNetworkOptionsCalls > updatesBeforeReset);
                var resetMakoConfig = reopenedVm.AppSettings.ToMakoConfiguration();
                Assert.IsNotNull(spy.LastMakoConfiguration);
                Assert.AreEqual((ulong) defaultNet.ApiRequestCooldown, resetMakoConfig.CooldownMs);
                Assert.AreEqual((ulong) defaultNet.ApiRequestCooldown, spy.LastMakoConfiguration.Value.CooldownMs);
                Assert.AreEqual(defaultNet.PixivDomainFronting.EnablePixivDomainFronting, resetMakoConfig.DomainFrontingEnabled);
                Assert.AreEqual(defaultNet.PixivDomainFronting.EnablePixivDomainFronting, spy.LastMakoConfiguration.Value.DomainFrontingEnabled);
                Assert.IsNull(ProxyHelper.ToMakoProxy(defaultNet.ProxySettings.ProxyType, defaultNet.ProxySettings.Proxy));
                var expectedDefaultProxy = ProxyHelper.GetEffectiveProxyUrl(resetNet);
                Assert.AreEqual(expectedDefaultProxy, resetMakoConfig.ProxyUrl);
                Assert.AreEqual(expectedDefaultProxy, spy.LastMakoConfiguration.Value.ProxyUrl);
                Assert.AreEqual(expectedDefaultProxy, spy.LastDownloadNetworkOptions?.ProxyUrl);
                Assert.AreEqual(defaultNet.MirrorHost, resetMakoConfig.MirrorHost);
                Assert.AreEqual(defaultNet.WebCookie, resetMakoConfig.WebCookie);
                CollectionAssert.AreEqual(defaultNet.PixivDomainFronting.PixivAppApiNameResolver, resetMakoConfig.HostIps[MakoHttpOptions.AppApiHost]);
            }
            finally
            {
                window.Close();
            }
        }));

    private static async Task RunWithSpyNetworkRuntimeAsync(Func<SpyNetworkRuntime, Task> action)
    {
        var inner = App.AppViewModel.AppServiceProvider;
        var spy = new SpyNetworkRuntime(inner.GetRequiredService<INetworkRuntime>(), App.AppViewModel.AppSettings);
        var previous = App.Services;
        App.Services = new SpyServiceProvider(inner, spy);
        try
        {
            await action(spy);
        }
        finally
        {
            App.Services = ReferenceEquals(previous, inner) ? null : previous;
        }
    }

    private static async Task<(SettingsPage Page, SettingsPageViewModel ViewModel, SettingsSubView SubView, PageTestHost Host, Window Window)> OpenNetworkSubViewAsync(
        ThemeVariant theme,
        int width)
    {
        var settingsPage = UiTestSession.Create<SettingsPage>();
        var vm = (SettingsPageViewModel) settingsPage.DataContext!;
        var host = new PageTestHost { Content = settingsPage };
        Assert.IsInstanceOfType<TabViewContainer>(host.Shell);
        var window = new Window
        {
            Width = width,
            Height = 800,
            RequestedThemeVariant = theme,
            Content = host.Shell
        };
        window.Show();
        await RenderAsync(window);
        var mainView = settingsPage.CurrentPage as SettingsMainView
            ?? throw new AssertFailedException("SettingsPage must initially push SettingsMainView.");
        var networkGroup = vm.LocalGroups.Single(static g => g.Token == nameof(AppSettings.NetworkSettings));
        var networkCard = mainView.GetVisualDescendants().OfType<SettingsCard>()
            .Single(candidate => ReferenceEquals(candidate.DataContext, networkGroup));
        networkCard.BringIntoView();
        await RenderAsync(window);
        networkCard.RaiseEvent(new RoutedEventArgs(SettingsCard.ClickEvent, networkCard));
        await UntilAsync(() => settingsPage.CurrentPage is SettingsSubView);
        await RenderAsync(window);
        var subView = (SettingsSubView) settingsPage.CurrentPage!;
        Assert.AreEqual(networkGroup.Header, subView.Header?.ToString());
        Assert.AreEqual(networkGroup.Count, subView.FindControl<ItemsControl>("ItemsControl")!.Items.Count);
        return (settingsPage, vm, subView, host, window);
    }

    private static async Task VerifyIPListInputValidationAndCollectionAsync(
        Window window,
        IPListInput input,
        ObservableCollection<string> collection,
        int index,
        Action<string>? verifyAddedIp = null,
        string? addedV4Override = null)
    {
        var addButton = input.FindControl<IconButton>("AddButton")!;
        var invalidBar = input.FindControl<InfoBar>("InvalidFormatInfoBar")!;
        var duplicateBar = input.FindControl<InfoBar>("DuplicatesInfoBar")!;
        var ipBox = input.FindControl<IPBox>("IPBox")!;
        var initialCount = collection.Count;

        // Invalid IP is not added and shows InvalidFormatInfoBar.
        await TypeIntoIPBoxAsync(window, input, "2001:db8::invalid");
        await ActivateButtonAsync(window, addButton);
        Assert.IsTrue(invalidBar.IsVisible);
        Assert.AreEqual("2001:db8::invalid", ipBox.Text);
        Assert.HasCount(initialCount, collection);

        // Valid IPv4 is added.
        var v4 = addedV4Override ?? $"198.51.100.{10 + index}";
        await TypeIntoIPBoxAsync(window, input, v4);
        await ActivateButtonAsync(window, addButton);
        Assert.IsFalse(invalidBar.IsVisible);
        Assert.IsFalse(duplicateBar.IsVisible);
        Assert.HasCount(initialCount + 1, collection);
        CollectionAssert.Contains(collection, v4);

        // Unnormalized IPv6 is normalized before adding.
        var rawV6 = $"2001:0db8:0000:0000:0000:0000:0000:00{10 + index:x2}";
        var normalizedV6 = $"2001:db8::{10 + index:x}";
        await TypeIntoIPBoxAsync(window, input, rawV6);
        await ActivateButtonAsync(window, addButton);
        Assert.IsFalse(invalidBar.IsVisible);
        Assert.HasCount(initialCount + 2, collection);
        CollectionAssert.Contains(collection, normalizedV6);
        verifyAddedIp?.Invoke(normalizedV6);

        // Duplicate IP shows DuplicatesInfoBar and does not add.
        await ActivateButtonAsync(window, addButton);
        Assert.IsTrue(duplicateBar.IsVisible);
        Assert.HasCount(initialCount + 2, collection);

        // Editing text clears DuplicatesInfoBar.
        await TypeIntoIPBoxAsync(window, input, $"198.51.100.{200 + index}");
        Assert.IsFalse(duplicateBar.IsVisible);

        // Duplicate again, then removing the IP updates ObservableCollection and clears DuplicatesInfoBar.
        await TypeIntoIPBoxAsync(window, input, normalizedV6);
        await ActivateButtonAsync(window, addButton);
        Assert.IsTrue(duplicateBar.IsVisible);

        var removeV6 = input.GetVisualDescendants().OfType<IconButton>()
            .Single(button => Equals(button.DataContext, normalizedV6));
        await ActivateButtonAsync(window, removeV6);
        Assert.IsFalse(duplicateBar.IsVisible);
        CollectionAssert.DoesNotContain(collection, normalizedV6);

        var removeV4 = input.GetVisualDescendants().OfType<IconButton>()
            .Single(button => Equals(button.DataContext, v4));
        await ActivateButtonAsync(window, removeV4);
        CollectionAssert.DoesNotContain(collection, v4);
        Assert.HasCount(initialCount, collection);
    }

    private static SettingsExpander FindExpander(Control root, string token) =>
        root.GetVisualDescendants().OfType<SettingsExpander>()
            .Single(expander => Equals(expander.Tag, token));

    private static SettingsCard FindCard(Control root, string token) =>
        root.GetVisualDescendants().OfType<SettingsCard>()
            .Single(card => Equals(card.Tag, token));

    private static void SelectEnumComboItem(EnumComboBox comboBox, Enum value)
    {
        var items = ((IEnumerable<SymbolComboBoxItem>) comboBox.ItemsSource!).ToList();
        var index = items.FindIndex(item => Equals(item.Value, value));
        Assert.IsTrue(index >= 0, $"Enum option {value} not found in EnumComboBox.");
        comboBox.SelectedIndex = index;
    }

    private static async Task CommitNumericTextAsync(Window window, NumericUpDown number, int value)
    {
        var editor = number.GetVisualDescendants().OfType<TextBox>().First();
        editor.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(editor.Focus(NavigationMethod.Tab));
        editor.SelectAll();
        window.KeyTextInput(value.ToString(CultureInfo.InvariantCulture));
        Press(window, Key.Enter, PhysicalKey.Enter);
        await RenderAsync(window);
    }

    private static async Task TypeIntoTextBoxAsync(Window window, TextBox textBox, string text)
    {
        textBox.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(textBox.Focus(NavigationMethod.Tab));
        textBox.SelectAll();
        window.KeyTextInput(text);
        await RenderAsync(window);
    }

    private static async Task TypeIntoIPBoxAsync(Window window, IPListInput list, string text)
    {
        var input = list.GetVisualDescendants().OfType<IPBox>().Single()
            .GetVisualDescendants().OfType<TextBox>().Single();
        await TypeIntoTextBoxAsync(window, input, text);
    }

    private static async Task ActivateButtonAsync(Window window, Button button)
    {
        button.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(button.IsEffectivelyVisible && button.IsEffectivelyEnabled);
        Assert.IsTrue(button.Focus(NavigationMethod.Tab));
        Press(window, Key.Space, PhysicalKey.Space);
        await RenderAsync(window);
    }

    private static async Task ActivateToggleAsync(Window window, ToggleSwitch toggle)
    {
        toggle.BringIntoView();
        await RenderAsync(window);
        Assert.IsTrue(toggle.IsEffectivelyVisible && toggle.IsEffectivelyEnabled);
        Assert.IsTrue(toggle.Focus(NavigationMethod.Tab));
        Press(window, Key.Space, PhysicalKey.Space);
        await RenderAsync(window);
    }

    private static void AssertWrapPanelWrapsSideBySide(IReadOnlyList<IPListInput> inputs, string context)
    {
        var p0 = inputs[0].TranslatePoint(default, inputs[0].FindAncestorOfType<WrapPanel>()!)
            ?? throw new AssertFailedException($"{context}: item 0 is detached.");
        var p1 = inputs[1].TranslatePoint(default, inputs[1].FindAncestorOfType<WrapPanel>()!)
            ?? throw new AssertFailedException($"{context}: item 1 is detached.");
        Assert.IsTrue(Math.Abs(p0.Y - p1.Y) <= 1 && p1.X > p0.X + inputs[0].Bounds.Width - 1,
            $"{context}: expected side-by-side wrapping on 1000 DIP, got p0={p0}, w0={inputs[0].Bounds.Width}, p1={p1}.");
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

    private static void AssertWithinContainer(Control container, Control control, string context)
    {
        var point = control.TranslatePoint(default, container);
        Assert.IsTrue(point is { } p
            && control.Bounds.Width > 0
            && p.X >= -1
            && p.X + control.Bounds.Width <= container.Bounds.Width + 1,
            $"{context} exceeded container width {container.Bounds.Width}: point={point}, bounds={control.Bounds}");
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

    private sealed class SpyNetworkRuntime(INetworkRuntime inner, AppSettings appSettings) : INetworkRuntime
    {
        public int AttachNameResolverHooksCalls { get; private set; }

        public int UpdateNetworkOptionsCalls { get; private set; }

        public MakoConfigurationDto? LastMakoConfiguration { get; private set; }

        public DownloadNetworkOptions? LastDownloadNetworkOptions { get; private set; }

        public void AttachNameResolverHooks()
        {
            AttachNameResolverHooksCalls++;
            inner.AttachNameResolverHooks();
        }

        public void UpdateNetworkOptions()
        {
            UpdateNetworkOptionsCalls++;
            LastMakoConfiguration = appSettings.ToMakoConfiguration();
            LastDownloadNetworkOptions = DownloadManager.GetEffectiveNetworkOptions(appSettings.NetworkSettings);
            inner.UpdateNetworkOptions();
        }
    }

    private sealed class SpyServiceProvider(IServiceProvider inner, INetworkRuntime spyRuntime) : IServiceProvider
    {
        public object? GetService(Type serviceType)
        {
            if (serviceType == typeof(INetworkRuntime))
                return spyRuntime;
            if (serviceType == typeof(SettingsPageViewModel))
                return ActivatorUtilities.CreateInstance<SettingsPageViewModel>(this);
            if (serviceType == typeof(IServiceProvider))
                return this;
            return inner.GetService(serviceType);
        }
    }
}
