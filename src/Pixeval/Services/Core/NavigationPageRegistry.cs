// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Frozen;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.Linq;
using Avalonia;
using Avalonia.Controls;
using MaterialSymbols;
using Pixeval.Config;

namespace Pixeval.Services.Core;

public static class NavigationPageRegistry
{
    private static readonly AttachedProperty<bool> _IsDestinationProperty =
        AvaloniaProperty.RegisterAttached<Page, bool>("IsNavigationDestination", typeof(NavigationPageRegistry));

    static NavigationPageRegistry()
    {
        AvaloniaHelper.Init();
    }

    public static List<NavigationPageDefinition> Pages { get; } = [];

    // 延迟到构造函数外赋值，确保Pages已赋值
    public static IReadOnlyDictionary<string, NavigationPageDefinition> PagesByKey
    {
        get
        {
            // Finish registration before freezing. Calling back from this type's
            // static constructor creates a cycle with AvaloniaHelper.Page(...).
            _ = AvaloniaHelper.PageTypeToHeaderMap;
            return field ??= Pages.ToFrozenDictionary(static definition => definition.Key, StringComparer.OrdinalIgnoreCase);
        }
    }

    public static bool TryGetPage(string key, [NotNullWhen(true)] out NavigationPageDefinition? definition) =>
        PagesByKey.TryGetValue(key, out definition);

    internal static Page MarkDestination(Page page)
    {
        page.SetValue(_IsDestinationProperty, true);
        return page;
    }

    internal static bool IsDestination(Page? page, Type type) =>
        page?.GetType() == type && page.GetValue(_IsDestinationProperty);

    public static IReadOnlyList<MaterialSymbolCodepoint> Symbols => field ??= Pages.Select(page => page.Icon)
        .Concat([MaterialSymbolCodepoint.Folder, MaterialSymbolCodepoint.FolderOpen, MaterialSymbolCodepoint.Favorite,
            MaterialSymbolCodepoint.EmojiObjects, MaterialSymbolCodepoint.Groups, MaterialSymbolCodepoint.Star])
        .Distinct()
        .OrderBy(symbol => symbol.ToString(), StringComparer.Ordinal)
        .ToArray();
}
