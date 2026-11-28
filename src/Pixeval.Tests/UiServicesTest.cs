using System;
using System.Threading.Tasks;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Services.Core;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class UiServicesTest
{
    [TestMethod]
    public void NotificationsQueueUntilHostAttaches()
    {
        var host = new UiHost();
        var notifications = new NotificationService(host);

        notifications.ShowSuccess("a");
        notifications.ShowError("b", "c");

        Assert.IsFalse(host.IsAttached);
        Assert.AreEqual(2, notifications.PendingCount);
    }

    [TestMethod]
    public async Task ServicesWithoutHostAreSilentNoOps()
    {
        var host = new UiHost();
        Assert.IsFalse(await new DialogService(host).ConfirmAsync("t", ""));
        Assert.IsNull(await new ClipboardService(host).GetTextAsync());
        await new LauncherService(host).LaunchUriAsync(new Uri("https://example.com"));
        Assert.AreEqual(0, (await new StoragePickerService(host).OpenFilesAsync(new())).Count);
    }
}
