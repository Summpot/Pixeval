// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Frozen;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.Linq;
using MaterialSymbols;
using Pixeval.Models.Navigation;

namespace Pixeval.Utilities;

public static class NavigationPageRegistry
{
    static NavigationPageRegistry()
    {
        AvaloniaHelper.Init();
    }

    public static List<NavigationPageDefinition> Pages { get; } = [];

    // 延迟到构造函数外赋值，确保Pages已赋值
    public static IReadOnlyDictionary<string, NavigationPageDefinition> PagesByKey => field ??=
        Pages.ToFrozenDictionary(static definition => definition.Key, StringComparer.OrdinalIgnoreCase);

    public static bool TryGetPage(string key, [NotNullWhen(true)] out NavigationPageDefinition? definition) =>
        PagesByKey.TryGetValue(key, out definition);

    public static IReadOnlyList<MaterialSymbolCodepoint> Symbols => field ??= Pages.Select(page => page.Icon)
        .Concat([MaterialSymbolCodepoint.Folder, MaterialSymbolCodepoint.FolderOpen, MaterialSymbolCodepoint.Favorite,
            MaterialSymbolCodepoint.EmojiObjects, MaterialSymbolCodepoint.Groups, MaterialSymbolCodepoint.Star])
        .Distinct()
        .OrderBy(symbol => symbol.ToString(), StringComparer.Ordinal)
        .ToArray();
}
