using System;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Headless;
using Mako.Model;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Misaki;
using Pixeval.Download;
using Pixeval.Models.Download.Tasks;
using Pixeval.Utilities;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class DownloadTaskGroupLifecycleTests
{
    public static AppBuilder BuildAvaloniaApp() => AppBuilder.Configure<App>()
        .UseSkia()
        .UseHeadless(new AvaloniaHeadlessPlatformOptions { UseHeadlessDrawing = false })
        .WithPixevalFonts();

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task RestartWaitsUntilEveryChildHasStopped(bool cancel)
    {
        await using var session = HeadlessUnitTestSession.StartNew(typeof(DownloadTaskGroupLifecycleTests));
        await session.Dispatch<bool>(async () =>
        {
            await using var app = (App) Application.Current!;
            var directory = Directory.CreateTempSubdirectory();
            var source = Path.Combine(directory.FullName, "source.txt");
            await File.WriteAllTextAsync(source, "complete child output");
            using var group = new ControlledGroup(Illustration.CreateDefault(), directory.FullName, source);
            using var client = new HttpClient();
            var attempts = group.Children.Select(child => child.StartAsync(client)).ToArray();
            try
            {
                await Task.WhenAll(group.Gates.Select(gate => gate.Entered.Task)).WaitAsync(TimeSpan.FromSeconds(10));
                if (cancel)
                    group.Cancel();
                else
                    group.Pause();

                var stoppedState = cancel ? DownloadState.Cancelled : DownloadState.Paused;
                var token = group.GetToken().Token;
                Assert.IsTrue(token.IsCancellationRequested);
                Assert.IsTrue(group.IsProcessing);
                group.Resume();
                group.Reset();
                Assert.AreEqual(token, group.GetToken().Token);
                Assert.IsTrue(group.Children.All(child => child.CurrentState == stoppedState));

                group.Gates[0].Released.SetResult();
                await attempts[0].WaitAsync(TimeSpan.FromSeconds(10));
                Assert.IsTrue(group.IsProcessing);
                group.Gates[1].Released.SetResult();
                await attempts[1].WaitAsync(TimeSpan.FromSeconds(10));
                Assert.IsFalse(group.IsProcessing);

                if (cancel)
                    group.Reset();
                else
                    group.Resume();
                Assert.IsFalse(group.GetToken().Token.IsCancellationRequested);
                await Task.WhenAll(group.Children.Select(child => child.StartAsync(client))).WaitAsync(TimeSpan.FromSeconds(10));
                Assert.AreEqual(DownloadState.Completed, group.CurrentState);
                Assert.IsTrue(group.Gates.All(gate => gate.Attempts is 2));
                Assert.IsTrue(group.Destinations.All(path => File.ReadAllText(path) == "complete child output"));
            }
            finally
            {
                foreach (var gate in group.Gates)
                    _ = gate.Released.TrySetResult();
                await Task.WhenAll(attempts).WaitAsync(TimeSpan.FromSeconds(10));
                directory.Delete(true);
            }
            return true;
        }, default);
    }

    private sealed class ControlledGroup : DownloadTaskGroup
    {
        internal Gate[] Gates { get; } = [new(), new()];
        internal ImageDownloadTask[] Children { get; }

        internal ControlledGroup(IArtworkInfo entry, string directory, string source)
            : base(entry, Path.Combine(directory, "group"))
        {
            Children = Enumerable.Range(0, 2).Select(index =>
                new ImageDownloadTask(new Uri(source), Path.Combine(directory, $"child-{index}.txt"))).ToArray();
            for (var index = 0; index < Children.Length; index++)
            {
                var gate = Gates[index];
                AddToTasksSet(Children[index]);
                // The final subscriber gates the real task before its first file read.
                Children[index].DownloadStartedAsync += async _ =>
                {
                    if (Interlocked.Increment(ref gate.Attempts) is not 1)
                        return;
                    gate.Entered.SetResult();
                    await gate.Released.Task;
                };
            }
        }

        public override ValueTask InitializeTaskGroupAsync() => ValueTask.CompletedTask;
        public override string OpenLocalDestination => TokenizedDestination;
        protected override Task AfterAllDownloadAsyncOverride(DownloadTaskGroup sender, CancellationToken token = default) => Task.CompletedTask;
        public override void Delete() { foreach (var child in Children) child.Delete(); }
    }

    private sealed class Gate
    {
        internal int Attempts;
        internal TaskCompletionSource Entered { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
        internal TaskCompletionSource Released { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
    }
}
