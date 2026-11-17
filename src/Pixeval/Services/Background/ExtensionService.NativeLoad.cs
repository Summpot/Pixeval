// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.Marshalling;
using Pixeval.Extensions.Common;
using Pixeval.Extensions.Common.Commands.Transformers;
using Pixeval.Extensions.Common.Downloaders;
using Pixeval.Extensions.Common.FormatProviders;
using Pixeval.Extensions.Common.Settings;
using Pixeval.Plugin;
using Pixeval.Utilities;

namespace Pixeval.Services.Background;

public sealed partial class ExtensionService
{
    public ExtensionHostLoadResult TryLoadHostWithResult(
        string path,
        ILogger logger,
        out ExtensionsHostModel? model,
        out string? outdatedVersion,
        string? uninstallTargetRelativePath = null)
    {
        model = null;
        outdatedVersion = null;
        var fullPath = Path.GetFullPath(path);
        uninstallTargetRelativePath ??= PluginEngine.GetUninstallTargetRelativePath(fullPath, AppInfo.ExtensionsFolder) ?? "";

        var libraryHandle = IntPtr.Zero;
        NativeLibrarySafeHandle? safeHandle = null;
        var libraryReferencedByWrapper = false;
        var libraryHandleTransferredToModel = false;
        try
        {
            // NativeLibrary.TryLoad with UseDllDirectoryForDependencies calls LoadLibraryExW with
            // LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR. When a full path is slightly below MAX_PATH (260),
            // .NET omits the \\?\ prefix, so combining the long directory with dependency DLL names
            // exceeds MAX_PATH and fails with ERROR_MOD_NOT_FOUND unless \\?\ is applied upfront.
            if (!NativeLibrary.TryLoad(
                    GetNativeLibraryLoadPath(fullPath),
                    typeof(ExtensionService).Assembly,
                    DllImportSearchPath.UseDllDirectoryForDependencies | DllImportSearchPath.SafeDirectories,
                    out libraryHandle))
                return ExtensionHostLoadResult.NativeLibraryLoadFailed;

            safeHandle = new NativeLibrarySafeHandle(libraryHandle);

            if (!NativeLibrary.TryGetExport(libraryHandle, nameof(GetExtensionsHost), out var getExtensionsHostPtr))
                return ExtensionHostLoadResult.MissingEntryPoint;

            var getExtensionsHost = Marshal.GetDelegateForFunctionPointer<GetExtensionsHost>(getExtensionsHostPtr);
            var result = getExtensionsHost(out var ppv);
            if (result is not 0)
                return ExtensionHostLoadResult.EntryPointInvocationFailed;

            var wrappers = new StrategyBasedComWrappers();
            object instance;
            try
            {
                instance = wrappers.GetOrCreateObjectForComInstance(ppv, CreateObjectFlags.UniqueInstance);
                safeHandle.KeepAliveFor(instance);
                libraryReferencedByWrapper = true;
            }
            finally
            {
                _ = Marshal.Release(ppv);
            }

            var rcw = (IExtensionsHost) instance;

            return TryLoadHostCore(
                rcw,
                fullPath,
                logger,
                safeHandle,
                uninstallTargetRelativePath,
                out model,
                out outdatedVersion,
                out libraryHandleTransferredToModel);
        }
        catch
        {
            return libraryHandle == IntPtr.Zero
                ? ExtensionHostLoadResult.NativeLibraryLoadFailed
                : ExtensionHostLoadResult.InitializationFailed;
        }
        finally
        {
            if (!libraryHandleTransferredToModel && !libraryReferencedByWrapper)
                safeHandle?.Dispose();
        }
    }

    private static string GetNativeLibraryLoadPath(string fullPath)
    {
        if (!OperatingSystem.IsWindows())
            return fullPath;

        if (fullPath.StartsWith(@"\\?\", StringComparison.Ordinal)
            || fullPath.StartsWith(@"\\.\", StringComparison.Ordinal))
            return fullPath;

        return fullPath.StartsWith(@"\\", StringComparison.Ordinal)
            ? $@"\\?\UNC\{fullPath[2..]}"
            : $@"\\?\{fullPath}";
    }

    internal ExtensionHostLoadResult TryLoadHostInstanceWithResult(
        IExtensionsHost host,
        string path,
        ILogger logger,
        out ExtensionsHostModel? model,
        out string? outdatedVersion,
        string? uninstallTargetRelativePath = null)
    {
        var fullPath = Path.GetFullPath(path);
        uninstallTargetRelativePath ??= PluginEngine.GetUninstallTargetRelativePath(fullPath, AppInfo.ExtensionsFolder) ?? "";
        return TryLoadHostCore(
            host,
            fullPath,
            logger,
            safeHandle: null,
            uninstallTargetRelativePath,
            out model,
            out outdatedVersion,
            out _);
    }

    private ExtensionHostLoadResult TryLoadHostCore(
        IExtensionsHost rcw,
        string path,
        ILogger logger,
        NativeLibrarySafeHandle? safeHandle,
        string uninstallTargetRelativePath,
        out ExtensionsHostModel? model,
        out string? outdatedVersion,
        out bool libraryHandleTransferredToModel)
    {
        model = null;
        outdatedVersion = null;
        libraryHandleTransferredToModel = false;

        try
        {
            if (rcw.SdkVersion != ExpectedSdkVersion)
            {
                outdatedVersion = rcw.SdkVersion;
                if (uninstallTargetRelativePath.Length is not 0)
                    _ = _outdatedExtensionHostUninstallTargets.Add(uninstallTargetRelativePath);
                return ExtensionHostLoadResult.OutdatedSdk;
            }

            rcw.Initialize(CultureInfo.CurrentCulture.Name, AppInfo.TempFolder,
                Path.GetDirectoryName(path) ?? AppInfo.ExtensionsFolder, logger);

            ref var values = ref CollectionsMarshal.GetValueRefOrAddDefault(_extensionSettings, rcw.ExtensionName, out var exists);
            if (!exists)
                values = [];

            model = new(rcw, values!)
            {
                Handle = safeHandle,
                HostLibraryPath = path,
                UninstallTargetRelativePath = uninstallTargetRelativePath
            };
            libraryHandleTransferredToModel = true;
        }
        catch
        {
            return ExtensionHostLoadResult.InitializationFailed;
        }

        var loadedModel = model;
        try
        {
            foreach (var extension in loadedModel.Extensions)
                extension.OnExtensionLoaded();
            LoadSettingsExtension(loadedModel, loadedModel.Extensions);
            loadedModel.IsPendingUninstall = _pendingExtensionUninstallTargets.Contains(loadedModel.UninstallTargetRelativePath);
            InsertHost(loadedModel);
            RegisterHostWithPluginEngine(loadedModel, path, logger);
            return ExtensionHostLoadResult.Loaded;
        }
        catch
        {
            loadedModel.Dispose();
            model = null;
            return ExtensionHostLoadResult.ExtensionLoadFailed;
        }
    }

    private void InsertHost(ExtensionsHostModel model)
    {
        model.PropertyChanged += OnHostModelPropertyChanged;
        for (var i = 0; i < HostModels.Count; ++i)
        {
            if (HostModels[i].Priority >= model.Priority)
            {
                HostModels.Insert(i, model);
                return;
            }
        }
        HostModels.Add(model);
    }

    private void RegisterHostWithPluginEngine(ExtensionsHostModel loadedModel, string path, ILogger logger)
    {
        try
        {
            var host = loadedModel.Host;
            var extDescriptors = loadedModel.Extensions.Select(ext => new PluginExtensionDescriptor(
                ext switch
                {
                    IImageTransformerCommandExtension => "image_transformer",
                    ITextTransformerCommandExtension => "text_transformer",
                    IDownloaderExtension => "downloader",
                    IStaticImageFormatProviderExtension => "static_image_format_provider",
                    IAnimatedImageFormatProviderExtension => "animated_image_format_provider",
                    INovelFormatProviderExtension => "novel_format_provider",
                    ISettingsExtension => "settings",
                    _ => "extension"
                },
                ext switch
                {
                    IEntryExtension entry => entry.Label ?? "",
                    IFormatProviderExtension fp => fp.FormatExtension ?? "",
                    _ => ext.GetType().Name
                },
                ext switch
                {
                    IEntryExtension entry => entry.Description ?? "",
                    IFormatProviderExtension fp => fp.FormatDescription ?? "",
                    _ => ""
                },
                ext.GetType().FullName ?? $"{host.ExtensionName}.{ext.GetType().Name}"
            )).ToList();

            var pluginMeta = new PluginMetadata(
                host.ExtensionName,
                host.ExtensionName,
                host.AuthorName ?? "",
                host.Version ?? "",
                host.Description ?? "",
                host.SdkVersion ?? CurrentVersion,
                path,
                extDescriptors,
                loadedModel.IsActive
            );

            PluginEngine.RegisterMetadata(pluginMeta);
            try { _ = PluginEngine.LoadPlugin(path); } catch { /* ignored */ }
        }
        catch (Exception ex)
        {
            if (logger is FileLogger fileLogger)
                fileLogger.LogWarning($"Failed to register plugin metadata with native engine for {path}", ex);
        }
    }
}
