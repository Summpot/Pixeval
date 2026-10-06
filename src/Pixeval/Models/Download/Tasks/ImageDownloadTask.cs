// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Runtime.InteropServices.Marshalling;
using System.Threading;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using Microsoft.Extensions.DependencyInjection;
using Pixeval.Download;
using Pixeval.Extensions.Common;
using Pixeval.Models.Extensions;
using Pixeval.Utilities;
using Pixeval.Utilities.IO;
using Pixeval.Utilities.IO.Caching;
using Pixeval.ViewModels;

namespace Pixeval.Models.Download.Tasks;

/// <summary>
/// 下载图片的任务，所有复杂的图片下载任务都会从这个类衍生
/// </summary>
public partial class ImageDownloadTask : ViewModelBase, ISingleDownloadTaskBase, IProgress<double>, IDisposable
{
    public ImageDownloadTask(Uri uri, string destination, DownloadState initState = DownloadState.Queued)
    {
        Uri = uri;
        Destination = destination;
        CurrentState = initState;
        if (initState is DownloadState.Completed or DownloadState.Cancelled or DownloadState.Error)
            ProgressPercentage = 100;
        DownloadStartedAsync += DownloadStartedAsyncOverride;
        DownloadStoppedAsync += DownloadStoppedAsyncOverride;
        DownloadErrorAsync += DownloadErrorAsyncOverride;
        AfterDownloadAsync += InvokeAfterDownloadAsyncOverride;
    }

    protected virtual Task DownloadStartedAsyncOverride(ImageDownloadTask sender) => Task.CompletedTask;

    protected virtual Task DownloadStoppedAsyncOverride(ImageDownloadTask sender) => Task.CompletedTask;

    protected virtual Task DownloadErrorAsyncOverride(ImageDownloadTask sender)
    {
        if (File.Exists(DownloadTempDestination))
            File.Delete(DownloadTempDestination);
        if (_hasCommittedDestination && File.Exists(DownloadDestination))
            File.Delete(DownloadDestination);
        return Task.CompletedTask;
    }

    protected virtual Task AfterDownloadAsyncOverride(ImageDownloadTask sender, CancellationToken token = default) => Task.CompletedTask;

    protected virtual bool RequiresPostProcessing => false;

    protected virtual Task ProcessDownloadedFileAsync(string source, string destination, CancellationToken token) => Task.CompletedTask;

    private Task InvokeAfterDownloadAsyncOverride(ImageDownloadTask sender, CancellationToken token) =>
        WasDownloadSkipped ? Task.CompletedTask : AfterDownloadAsyncOverride(sender, token);

    public Uri Uri { get; }

    public string Destination { get; }

    protected virtual string DownloadDestination => Destination;

    private string DownloadTempDestination => DownloadDestination + IoHelper.PixevalTempExtension;

    internal bool WasDownloadSkipped { get; private set; }

    protected virtual bool OverwriteDownloadedFile =>
        App.AppViewModel.AppSettings.DownloadSettings.OverwriteDownloadedFile;

    [ObservableProperty]
    public partial DownloadState CurrentState { get; protected set; }

    [ObservableProperty]
    public partial double ProgressPercentage { get; protected set; }

    [ObservableProperty]
    public partial ulong DownloadedBytes { get; protected set; }

    [ObservableProperty]
    public partial ulong TotalBytes { get; protected set; }

    [ObservableProperty]
    public partial string? ErrorMessage { get; protected set; }

    [ObservableProperty]
    public partial bool IsProcessing { get; private set; }

    protected CancellationTokenSource CancellationTokenSource { get; private set; } = new();

    private bool _isRunning;

    private readonly SemaphoreSlim _runLock = new(1, 1);

    private bool _isCompleting;

    private int _attemptVersion;

    private bool _isDisposed;

    private bool _hasCommittedDestination;

    private async Task SetRunningAsync(bool value, bool suppressDownloadStartedAsync = false)
    {
        if (value == _isRunning)
            return;
        _isRunning = value;
        if (!value)
            await DownloadStoppedAsync.Invoke(this);
        else if (!suppressDownloadStartedAsync)
            await DownloadStartedAsync.Invoke(this);
    }

    private async Task PendingCompleteAsync()
    {
        ProgressPercentage = 100;
        _isCompleting = true;
        CurrentState = DownloadState.Completed;
        await Task.Run(async () => await AfterDownloadAsync.Invoke(this, CancellationTokenSource.Token), CancellationTokenSource.Token);
    }

    private async Task CommitDownloadedFileAsync(bool overwrite)
    {
        var token = CancellationTokenSource.Token;
        token.ThrowIfCancellationRequested();
        var preparedFile = DownloadTempDestination;
        try
        {
            if (RequiresPostProcessing)
            {
                preparedFile += ".formatted";
                if (File.Exists(preparedFile))
                    File.Delete(preparedFile);
                CurrentState = DownloadState.Pending;
                ProgressPercentage = 100;
                await Task.Run(() => ProcessDownloadedFileAsync(DownloadTempDestination, preparedFile, token), token);
                token.ThrowIfCancellationRequested();
            }
            _hasCommittedDestination = DownloadTaskFileHelper.CommitDownloadedFile(
                preparedFile,
                DownloadDestination,
                overwrite);
            WasDownloadSkipped = !_hasCommittedDestination;
        }
        finally
        {
            if (RequiresPostProcessing)
            {
                if (File.Exists(preparedFile))
                    File.Delete(preparedFile);
                if (File.Exists(DownloadTempDestination))
                    File.Delete(DownloadTempDestination);
            }
        }
        // Group finalization observes completed raw children through this event.
        // Single-file conversion must finish before publishing that completion.
        await PendingCompleteAsync();
    }

    private async Task SetErrorAsync(Exception ex)
    {
        _isCompleting = true;
        ErrorMessage = ex.ToString();
        CurrentState = DownloadState.Error;
        await DownloadErrorAsync.Invoke(this);
    }

    internal void UpdateProgress(double percentage, ulong downloadedBytes = 0, ulong totalBytes = 0)
    {
        ProgressPercentage = percentage;
        DownloadedBytes = downloadedBytes;
        TotalBytes = totalBytes;
    }

    internal void SetNativeState(DownloadState state)
    {
        CurrentState = state;
    }

    internal void SetNativeError(string message)
    {
        ErrorMessage = message;
        CurrentState = DownloadState.Error;
        _ = DownloadErrorAsync?.Invoke(this);
    }

    internal async Task OnNativeCompletedAsync(string destination)
    {
        _hasCommittedDestination = true;
        WasDownloadSkipped = false;
        await PendingCompleteAsync();
    }

    public virtual async Task StartAsync(HttpClient httpClient)
    {
        // A group can enable retry from its final child completion callback.
        // Accept that queued attempt, but do not reuse its files until the old
        // callback and stopped event have both unwound.
        await _runLock.WaitAsync();
        try
        {
            await StartCoreAsync(httpClient);
        }
        finally
        {
            _runLock.Release();
        }
    }

    private async Task StartCoreAsync(HttpClient httpClient)
    {
        if (_isDisposed || CurrentState is not DownloadState.Queued)
            return;
        var token = CancellationTokenSource.Token;
        var attemptVersion = Volatile.Read(ref _attemptVersion);
        try
        {
            _isCompleting = false;
            CurrentState = DownloadState.Running;
            await SetRunningAsync(true);
            WasDownloadSkipped = false;
            _hasCommittedDestination = false;
            var overwrite = OverwriteDownloadedFile;

            // Partial downloads are never resumed; a new run always starts from a known empty file.
            if (File.Exists(DownloadTempDestination))
                File.Delete(DownloadTempDestination);
            if (DownloadTaskFileHelper.ShouldSkipExistingFile(Destination, overwrite))
            {
                WasDownloadSkipped = true;
                await PendingCompleteAsync();
                return;
            }

            if (Uri.Scheme is "http" or "https")
            {
                if (CacheHelper.TryGetStream(Uri.OriginalString) is { } stream)
                {
                    await using (var fs = FileHelper.OpenAsyncWriteCreateParent(DownloadTempDestination))
                        await stream.CopyToAsync(fs, CancellationTokenSource.Token);
                    await CommitDownloadedFileAsync(overwrite);
                    return;
                }

                if (GetExtensionService().ActiveDownloaders.FirstOrDefault() is { } downloader)
                {
                    var notifier = new ProgressNotifier(this, token);
                    try
                    {
                        FileHelper.CreateParentDirectory(DownloadTempDestination);
                        downloader.Download(notifier, Uri.OriginalString, DownloadTempDestination);
                        // The downloader ABI has no cancellation method. Keep the
                        // attempt alive until the writer releases its destination;
                        // pause/cancel must not let a new attempt reuse that file.
                        var error = await notifier.Completion;
                        token.ThrowIfCancellationRequested();
                        if (error is null)
                            await CommitDownloadedFileAsync(overwrite);
                        else
                            await SetErrorAsync(error);
                    }
                    finally
                    {
                        notifier.StopReporting();
                        if (token.IsCancellationRequested && File.Exists(DownloadTempDestination))
                            File.Delete(DownloadTempDestination);
                    }
                    return;
                }
            }

            await DownloadDirectlyAsync(httpClient, overwrite);
        }
        catch (Exception) when (token.IsCancellationRequested || attemptVersion != Volatile.Read(ref _attemptVersion))
        {
            // A late provider result belongs to the cancelled attempt. A final
            // child callback can also throw after its group has queued a retry.
        }
        catch (Exception ex)
        {
            await SetErrorAsync(ex);
        }
        finally
        {
            await SetRunningAsync(false);
            _isCompleting = false;
            IsProcessing = false;
        }
    }

    private async Task DownloadDirectlyAsync(HttpClient httpClient, bool overwrite)
    {
        Exception? ex;
        await using (var fileStream = FileHelper.OpenAsyncWriteCreateParent(DownloadTempDestination))
        {
            ex = await httpClient.DownloadStreamAsync(fileStream, Uri, this, fileStream.Length,
                token: CancellationTokenSource.Token);
        }

        switch (ex)
        {
            case null:
                await CommitDownloadedFileAsync(overwrite);
                break;
            case TaskCanceledException: break;
            default: await SetErrorAsync(ex); break;
        }
    }

    public void Reset()
    {
        if (_isDisposed || (_isRunning && !_isCompleting) || CurrentState is not (DownloadState.Completed or DownloadState.Error or DownloadState.Cancelled))
            return;
        Interlocked.Increment(ref _attemptVersion);
        IsProcessing = true;
        ErrorMessage = null;
        ProgressPercentage = 0;
        WasDownloadSkipped = false;
        _hasCommittedDestination = false;
        DeleteForReset();
        if (CancellationTokenSource.IsCancellationRequested)
        {
            CancellationTokenSource.Dispose();
            CancellationTokenSource = new();
        }
        CurrentState = DownloadState.Queued;
        DownloadTryReset?.Invoke(this);
        IsProcessing = false;
    }

    public void Pause()
    {
        if (_isDisposed || CurrentState is not (DownloadState.Queued or DownloadState.Running))
            return;
        IsProcessing = true;
        CancellationTokenSource.Cancel();
        CurrentState = DownloadState.Paused;
        DownloadPaused?.Invoke(this);
        IsProcessing = _isRunning;
    }

    public void Resume()
    {
        if (_isDisposed || _isRunning || CurrentState is not DownloadState.Paused)
            return;
        IsProcessing = true;
        if (CancellationTokenSource.IsCancellationRequested)
        {
            CancellationTokenSource.Dispose();
            CancellationTokenSource = new();
        }
        CurrentState = DownloadState.Queued;
        DownloadTryResume?.Invoke(this);
        IsProcessing = false;
    }

    public void Cancel()
    {
        if (_isDisposed || CurrentState is not (DownloadState.Paused or DownloadState.Pending or DownloadState.Running or DownloadState.Queued))
            return;
        IsProcessing = true;
        CancellationTokenSource.Cancel();
        CurrentState = DownloadState.Cancelled;
        DownloadCancelled?.Invoke(this);
        IsProcessing = _isRunning;
    }

    protected virtual void DeleteForReset()
    {
        // A failed/cancelled replacement still owns the previous usable output.
        if (RequiresPostProcessing && OverwriteDownloadedFile)
        {
            if (File.Exists(DownloadTempDestination))
                File.Delete(DownloadTempDestination);
            return;
        }
        Delete();
    }

    public virtual void Delete()
    {
        if (File.Exists(DownloadDestination))
            File.Delete(DownloadDestination);

        if (File.Exists(DownloadTempDestination))
            File.Delete(DownloadTempDestination);
    }

    public string OpenLocalDestination => Destination;

    /// <summary>
    /// 任务开始时会触发一次
    /// </summary>
    public event Func<ImageDownloadTask, Task> DownloadStartedAsync;

    /// <summary>
    /// 任务停止（包括完成时）会触发一次
    /// </summary>
    public event Func<ImageDownloadTask, Task> DownloadStoppedAsync;

    /// <summary>
    /// 任务出现错误时会触发一次
    /// </summary>
    public event Func<ImageDownloadTask, Task> DownloadErrorAsync;

    public event Action<ImageDownloadTask>? DownloadTryResume;

    public event Action<ImageDownloadTask>? DownloadTryReset;

    public event Action<ImageDownloadTask>? DownloadPaused;

    public event Action<ImageDownloadTask>? DownloadCancelled;

    public event Func<ImageDownloadTask, CancellationToken, Task> AfterDownloadAsync;

    private static ExtensionService GetExtensionService() =>
        App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();

    void IProgress<double>.Report(double value) => ProgressPercentage = value;

    public void Dispose()
    {
        GC.SuppressFinalize(this);
        if (_isDisposed)
            return;

        _isDisposed = true;
        CancellationTokenSource.Cancel();
        CancellationTokenSource.Dispose();
    }

    [GeneratedComClass]
    private partial class ProgressNotifier(IProgress<double> progress, CancellationToken token)
        : IProgressNotifier
    {
        private readonly object _gate = new();

        private readonly TaskCompletionSource<Exception?> _completion = new(TaskCreationOptions.RunContinuationsAsynchronously);

        private IProgress<double>? _progress = progress;

        private bool _finished;

        public Task<Exception?> Completion => _completion.Task;

        public void ProgressChanged(double value)
        {
            lock (_gate)
                if (!token.IsCancellationRequested)
                    _progress?.Report(value);
        }

        public void Completed() => Finish(null, false);

        public void Aborted(IException? exception) => Finish(exception, true);

        private void Finish(IException? exception, bool aborted)
        {
            lock (_gate)
            {
                if (_finished)
                    return;
                _finished = true;
                _progress = null;
            }

            Exception? error = null;
            if (aborted)
                try
                {
                    error = exception?.ToException() ?? new OperationCanceledException();
                }
                catch (Exception ex)
                {
                    // Exception metadata comes from the external provider too.
                    // A broken getter must not leave the acknowledged run pending.
                    error = ex;
                }
            _completion.TrySetResult(error);
        }

        public void StopReporting()
        {
            lock (_gate)
            {
                _finished = true;
                _progress = null;
            }
        }
    }
}
