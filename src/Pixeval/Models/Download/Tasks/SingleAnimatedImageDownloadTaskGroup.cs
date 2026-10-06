// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Microsoft.Extensions.DependencyInjection;
using Misaki;
using Pixeval.Extensions.Common.FormatProviders;
using Pixeval.Models.Extensions;
using Pixeval.Models.Options;
using Pixeval.Native.Media;
using Pixeval.Native.Storage;
using Pixeval.Utilities;
using Pixeval.Utilities.IO;

namespace Pixeval.Models.Download.Tasks;

public class SingleAnimatedImageDownloadTaskGroup : SingleImageDownloadTaskGroupBase
{
    public ISingleAnimatedImage Entry => (ISingleAnimatedImage) DatabaseEntry.Entry!;

    private UgoiraDownloadFormatToken DestinationUgoiraFormat { get; }

    public SingleAnimatedImageDownloadTaskGroup(
        ISingleAnimatedImage entry,
        string destination,
        int? workSubscriptionId = null) : base(entry, destination, workSubscriptionId)
    {
        if (entry.PreferredAnimatedImageType is not SingleAnimatedImageType.SingleZipFile and not SingleAnimatedImageType.SingleFile)
            throw new InvalidOperationException($"{nameof(ISingleAnimatedImage.PreferredAnimatedImageType)} should be {nameof(SingleAnimatedImageType.SingleZipFile)} or {nameof(SingleAnimatedImageType.SingleFile)}");
        DestinationUgoiraFormat = IoHelper.GetAvailableUgoiraDownloadFormatToken();
        DatabaseEntry.FormatToken = DestinationUgoiraFormat.Value;
    }

    public SingleAnimatedImageDownloadTaskGroup(IDownloadHistoryEntry entry) : base(entry)
    {
        DestinationUgoiraFormat = GetFormatToken(entry);
    }

    protected override bool RequiresPostProcessing => DestinationUgoiraFormat.IsExtension;

    protected override async Task ProcessDownloadedFileAsync(string source, string destination, CancellationToken token)
    {
        var ext = DestinationUgoiraFormat.ExtensionFormatExtension ?? IoHelper.GetUgoiraExtension(DestinationUgoiraFormat);
        if (ext is not null)
        {
            await FormatNativeOrExtensionAsync(source, destination, ext, token);
            return;
        }

        var builtInFormat = DestinationUgoiraFormat.BuiltInFormat ?? UgoiraDownloadFormatToken.DefaultBuiltInFormat;
        if (builtInFormat is UgoiraDownloadFormat.Original)
            return;

        throw new NotSupportedException(builtInFormat.ToString());
    }

    private async Task FormatNativeOrExtensionAsync(string source, string destination, string extension, CancellationToken token)
    {
        var nativeFormat = extension.ToLowerInvariant() switch
        {
            "gif" => UgoiraFormat.Gif,
            "png" or "apng" => UgoiraFormat.Apng,
            "webp" => UgoiraFormat.Webp,
            "mp4" => UgoiraFormat.Mp4,
            _ => (UgoiraFormat?)null
        };

        if (nativeFormat is { } targetFormat && Entry.PreferredAnimatedImageType == SingleAnimatedImageType.SingleZipFile)
        {
            var delaySource = Entry.ZipImageDelays
                ?? throw new InvalidDataException("The animation archive has no frame delays.");
            await delaySource.TryPreloadListAsync(Entry, token);
            token.ThrowIfCancellationRequested();
            var uDelays = delaySource.Select(d => (uint)Math.Max(1, d)).ToList();
            await MediaEngine.Shared.SynthesizeUgoiraAsync(source, destination, targetFormat, uDelays);
            return;
        }

        if (GetExtensionService().GetAnimatedImageFormatProvider(extension) is { } provider)
        {
            await FormatByExtensionAsync(provider, source, destination, token);
            return;
        }

        throw new NotSupportedException(extension);
    }

    private async Task FormatByExtensionAsync(IAnimatedImageFormatProviderExtension provider, string source, string destination, CancellationToken token)
    {
        IReadOnlyDictionary<Stream, int>? streams = null;
        List<Stream> ownedStreams = [];
        try
        {
            switch (Entry.PreferredAnimatedImageType)
            {
                case SingleAnimatedImageType.SingleZipFile:
                    var delaySource = Entry.ZipImageDelays
                        ?? throw new InvalidDataException("The animation archive has no frame delays.");
                    await delaySource.TryPreloadListAsync(Entry, token);
                    token.ThrowIfCancellationRequested();
                    var delays = delaySource.ToArray();
                    await using (var read = File.OpenAsyncRead(source))
                    using (var archive = new ZipArchive(read, ZipArchiveMode.Read, true))
                    {
                        if (archive.Entries.Count == 0 || archive.Entries.Count != delays.Length)
                            throw new InvalidDataException("The animation archive must contain at least one frame and exactly one delay per frame.");
                        var frames = new Dictionary<Stream, int>(archive.Entries.Count);
                        for (var i = 0; i < archive.Entries.Count; i++)
                        {
                            token.ThrowIfCancellationRequested();
                            var frame = Streams.RentStream();
                            // Register ownership before opening/copying an entry,
                            // so an error in this or a later entry releases every frame.
                            ownedStreams.Add(frame);
                            await using var input = await archive.Entries[i].OpenAsync(token);
                            await input.CopyToAsync(frame, token);
                            frame.Position = 0;
                            frames.Add(frame, delays[i]);
                        }
                        streams = frames;
                    }
                    break;
                case SingleAnimatedImageType.SingleFile:
                    await using (var read = File.OpenAsyncRead(source))
                        streams = await IoHelper.SplitAnimatedImageStreamAsync(read);
                    ownedStreams.AddRange(streams.Keys);
                    break;
                default:
                    throw new NotSupportedException(Entry.PreferredAnimatedImageType.ToString());
            }

            token.ThrowIfCancellationRequested();
            await provider.FormatImageAsync(streams, destination);
        }
        finally
        {
            foreach (var stream in ownedStreams)
                await stream.DisposeAsync();
        }
    }

    private static UgoiraDownloadFormatToken GetFormatToken(IDownloadHistoryEntry entry)
    {
        if (!string.IsNullOrWhiteSpace(entry.FormatToken))
            return IoHelper.GetAvailableUgoiraDownloadFormatToken(entry.FormatToken);

        return UgoiraDownloadFormatToken.Default;
    }

    private static ExtensionService GetExtensionService() =>
        App.AppViewModel.AppServiceProvider.GetRequiredService<ExtensionService>();
}
