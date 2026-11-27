using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Interactivity;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.AppManagement.Settings;
using Pixeval.I18N;
using Pixeval.Models.Settings.Entries;
using Pixeval.Utilities;
using Pixeval.Views.Settings;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class AddressListSettingsTest
{
    [ClassInitialize]
    public static void Initialize(TestContext _)
    {
        var projectPath = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "..", "..", "..", "Pixeval"));
        I18NManager.CandidatePaths.Add(projectPath);
        I18NManager.Register(new JsonMarkdownLangPlugin(), LanguageHelper.DefaultLanguage);
    }

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task IpListHasReadableRowsAndSingleClickRemoval(bool dark)
    {
        await using var session = HeadlessUnitTestSession.StartNew(typeof(MaterialThemeIntegrationTest.MaterialTestApplication));
        await session.Dispatch(() =>
        {
            Application.Current!.RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light;
            var settings = new PixivDomainFrontingSettings { PixivAppApiNameResolver = ["104.18.42.239", "172.64.145.17"] };
            var addresses = new StringListSettingsValue(StringListKind.Address) { Entry = new IPSetSettingsEntry<PixivDomainFrontingSettings>(settings, value => value.PixivAppApiNameResolver), Width = 360 };
            var window = new Window { Width = 500, Height = 320, Content = addresses };
            try
            {
                window.Show();
                Render(window);
                var remove = addresses.GetVisualDescendants().OfType<Button>().Single(button => button.DataContext is "104.18.42.239");
                Assert.IsTrue(remove.IsEnabled);
                remove.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Render(window);
                CollectionAssert.AreEqual(new[] { "172.64.145.17" }, settings.PixivAppApiNameResolver);
            }
            finally
            {
                window.Close();
            }
        }, CancellationToken.None);
    }

    private static void Render(Window window)
    {
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
        AvaloniaHeadlessPlatform.ForceRenderTimerTick(1);
        using var frame = window.CaptureRenderedFrame();
        Assert.IsNotNull(frame);
    }
}
