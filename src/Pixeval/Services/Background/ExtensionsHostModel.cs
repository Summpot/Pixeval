// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Avalonia.Controls;
using Avalonia.Media.Imaging;
using CommunityToolkit.Mvvm.ComponentModel;
using Material3Expressive.Foundation.Rendering;
using MaterialSymbols;
using Microsoft.Win32.SafeHandles;
using Pixeval.Extensions.Common;
using Pixeval.Localization;
using Pixeval.Utilities;

namespace Pixeval.Services.Background;

public sealed partial class ExtensionsHostModel(
    IExtensionsHost host,
    Dictionary<string, object?> values) : Pixeval.ViewModels.ViewModelBase, IDisposable
{
    private IExtensionsHost? _host = host;

    public IExtensionsHost Host => _host ?? throw new ObjectDisposedException(nameof(ExtensionsHostModel));

    public bool IsActive
    {
        get => Values.TryGetTargetOrAddDefault(nameof(IsActive), true);
        set
        {
            if (Values.TryGetTargetOrAddDefault(nameof(IsActive), true) == value)
                return;
            Values[nameof(IsActive)] = value;
            OnPropertyChanged();
        }
    }

    public int Priority
    {
        get => Values.TryGetTargetOrAddDefault(nameof(Priority), 0);
        set => Values[nameof(Priority)] = value;
    }

    public string Name { get; } = host.ExtensionName;

    public string Description { get; } = host.Description;

    public string Author { get; } = host.AuthorName;

    public string Version { get; } = host.Version;

    public Uri? Link { get; } = Uri.TryCreate(host.ExtensionLink, UriKind.RelativeOrAbsolute, out var uri) ? uri : null;

    public Uri? HelpLink { get; } = host.HelpLink is { } helpLink && !string.IsNullOrWhiteSpace(helpLink)
        && Uri.TryCreate(helpLink, UriKind.RelativeOrAbsolute, out var uri) ? uri : null;

    public string HostLibraryPath { get; init; } = "";

    public string UninstallTargetRelativePath { get; init; } = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(UninstallCommandLabel))]
    [NotifyPropertyChangedFor(nameof(UninstallCommandIcon))]
    public partial bool IsPendingUninstall { get; set; }

    public string UninstallCommandLabel => Strings.GetString(IsPendingUninstall
        ? nameof(Strings.ExtensionsPageCancelPendingUninstallExtensionsButtonLabel)
        : nameof(Strings.ExtensionsPageUninstallExtensionsButtonLabel));

    public MaterialSymbolCodepoint UninstallCommandIcon => IsPendingUninstall ? MaterialSymbolCodepoint.Undo : MaterialSymbolCodepoint.Delete;

    private NativeLibrarySafeHandle? _handle;

    internal NativeLibrarySafeHandle? Handle
    {
        get => _handle;
        init
        {
            _handle = value;
            foreach (var extension in Extensions)
                value?.KeepAliveFor(extension);
        }
    }

    private bool _isDisposed;

    /// <summary>
    /// 不能缓存<see cref="ExtensionsHostModel.Icon"/>
    /// </summary>
    public Control Icon
    {
        get
        {
            try
            {
                if (Host.Icon is { Length: > 0 } icon)
                    return new Image { Source = new Bitmap(Streams.RentStream(icon)) };
            }
            catch
            {
                // ignored
            }

            return new MaterialSymbol { Symbol = MaterialSymbolCodepoint.Extension };
        }
    }

    public Dictionary<string, object?> Values { get; } = values;

    public IReadOnlyList<IExtension> Extensions { get; private set; } = host.Extensions;

    public void Dispose()
    {
        if (_isDisposed)
            return;

        _isDisposed = true;
        // COM wrappers may still be held by a settings page or an in-flight command.
        // Their finalizers must release native interfaces before the library is freed.
        _host = null;
        Extensions = [];
        _handle = null;
    }
}

internal sealed class NativeLibrarySafeHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    private static readonly ConditionalWeakTable<object, List<NativeLibrarySafeHandle>> _Owners = new();

    public NativeLibrarySafeHandle(nint handle) : base(true)
    {
        SetHandle(handle);
    }

    internal void KeepAliveFor(object owner)
    {
        // Ephemeron values do not root their keys. Once every wrapper is unreachable,
        // normal COM finalizers run before this SafeHandle's critical finalizer.
        var handles = _Owners.GetOrCreateValue(owner);
        lock (handles)
            handles.Add(this);
    }

    protected override bool ReleaseHandle()
    {
        NativeLibrary.Free(handle);
        return true;
    }
}
