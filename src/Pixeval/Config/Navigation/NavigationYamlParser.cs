// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using Avalonia.Controls;
using FluentIcons.Common;
using MaterialSymbols;
using Pixeval.Localization;
using Pixeval.Config;
using Pixeval.Utilities;

namespace Pixeval.Config;

public static class NavigationYamlParser
{
    public static NavigationParseResult Parse(string? yaml)
    {
        var text = string.IsNullOrWhiteSpace(yaml) ? NavigationMenuYaml.DefaultYaml : yaml;
        var knownPages = NavigationPageRegistry.PagesByKey.Keys.ToList();
        var knownIcons = Enum.GetNames<Symbol>().Concat(Enum.GetNames<MaterialSymbolCodepoint>()).Distinct().ToList();

        var rawResult = PixevalConfigMethods.ParseNavigationYaml(text, knownPages, knownIcons, null);

        var diagnostics = rawResult.Diagnostics
            .Select(static d => d with { Message = FormatDiagnosticMessage(d) })
            .ToList();

        var document = rawResult.Settings;
        NavigationConfiguration? configuration = null;

        if (document is { } doc && diagnostics.Count is 0)
        {
            var newTab = string.IsNullOrWhiteSpace(doc.NewTab) ? null : doc.NewTab.Trim();
            NavigationPageDefinition? newTabDefinition = null;
            if (newTab is not null)
                NavigationPageRegistry.TryGetPage(newTab, out newTabDefinition);

            var header = BuildItems(doc.Header);
            var footer = BuildItems(doc.Footer);

            configuration = new NavigationConfiguration(newTab, newTabDefinition, header, footer);
        }

        return rawResult with
        {
            Diagnostics = diagnostics,
            Configuration = configuration
        };
    }

    public static NavigationConfiguration ParseOrDefault(string? yaml)
    {
        var result = Parse(yaml);
        if (result.Configuration is { } configuration)
            return configuration;

        var parseResult = Parse(
            Design.IsDesignMode
                ? NavigationMenuYaml.DefaultYamlForDesigner
                : NavigationMenuYaml.DefaultYaml);
        return parseResult.Configuration!;
    }

    private static List<NavigationMenuItem> BuildItems(IReadOnlyList<NavigationYamlItem>? source)
    {
        if (source is null || source.Count is 0)
            return [];

        var items = new List<NavigationMenuItem>();
        foreach (var item in source)
        {
            if (item.Page is not null && !string.IsNullOrWhiteSpace(item.Page))
            {
                if (BuildPageItem(item) is { } pageItem)
                    items.Add(pageItem);
            }
            else if (item.Folder is not null && !string.IsNullOrWhiteSpace(item.Folder))
            {
                items.Add(BuildFolderItem(item));
            }
        }

        return items;
    }

    private static NavigationPageItem? BuildPageItem(NavigationYamlItem source)
    {
        var page = source.Page!.Trim();
        if (!NavigationPageRegistry.TryGetPage(page, out var definition))
            return null;

        var icon = ResolveIcon(source.Icon, definition.Icon);
        var (header, headerSource) = ResolveDisplayText(source.Title, definition.Header);

        return new NavigationPageItem(
            definition.PageType,
            definition.Key,
            header,
            headerSource,
            icon,
            definition.NeedLogin) { IconSource = source.Icon?.Trim() };
    }

    private static NavigationFolderItem BuildFolderItem(NavigationYamlItem source)
    {
        var folder = source.Folder!.Trim();
        var children = BuildItems(source.Children);
        var icon = ResolveIcon(source.Icon, MaterialSymbolCodepoint.Folder);
        var (header, headerSource) = ResolveDisplayText(folder, folder);
        var needLogin = children.Count > 0 && children.All(static child => child.NeedLogin);

        return new NavigationFolderItem(
            header,
            headerSource,
            icon,
            needLogin,
            children) { IconSource = source.Icon?.Trim() };
    }

    private static MaterialSymbolCodepoint ResolveIcon(string? icon, MaterialSymbolCodepoint fallback)
    {
        if (string.IsNullOrWhiteSpace(icon))
            return fallback;

        if (Enum.TryParse<MaterialSymbolCodepoint>(icon.Trim(), true, out var material) && Enum.IsDefined(material))
            return material;
        return Enum.TryParse<Symbol>(icon.Trim(), true, out var symbol) ? MaterialIconMap.FromLegacy(symbol, fallback) : fallback;
    }

    private static (string Header, string? Source) ResolveDisplayText(string? text, string fallback)
    {
        if (string.IsNullOrWhiteSpace(text))
            return (fallback, null);

        var trimmed = text.Trim();
        if (!trimmed.StartsWith('$'))
            return (trimmed, trimmed);

        if (trimmed.StartsWith("$$", StringComparison.Ordinal))
            return (trimmed[1..], trimmed);

        var resourceKey = trimmed[1..].Trim();
        if (resourceKey.Length is not 0 && MessageKeys.TryGet(resourceKey, out var value))
            return (value, trimmed);

        return (trimmed, trimmed);
    }

    private static string FormatDiagnosticMessage(NavigationDiagnostic diagnostic)
    {
        return diagnostic.Kind switch
        {
            NavigationDiagnosticKind.YamlSyntaxError => diagnostic.Arguments.Count > 0 ? diagnostic.Arguments[0] : diagnostic.Message,
            NavigationDiagnosticKind.BothHeaderAndFooterEmpty => Strings.NavigationYamlParserDiagnosticsBothHeaderAndFooterEmpty(),
            NavigationDiagnosticKind.MenuMustContainSettingsPage => Strings.NavigationYamlParserDiagnosticsMenuMustContainSettingsPage(),
            NavigationDiagnosticKind.EmptyFolder => Strings.NavigationYamlParserDiagnosticsEmptyFolderFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.FieldNotAllowed => Strings.NavigationYamlParserDiagnosticsFieldNotAllowedFormatted(item: diagnostic.Arguments[0], field: diagnostic.Arguments[1]),
            NavigationDiagnosticKind.I18nResourceKeyEmpty => Strings.NavigationYamlParserDiagnosticsI18NResourceKeyEmptyFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.ItemMustHaveEitherPageOrFolder => Strings.NavigationYamlParserDiagnosticsItemMustHaveEitherPageOrFolderFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.MaxDepthExceededFolder => Strings.NavigationYamlParserDiagnosticsMaxDepthExceededFolderFormatted(item: diagnostic.Arguments[0], maxDepth: diagnostic.Arguments[1]),
            NavigationDiagnosticKind.MaxDepthExceeded => Strings.NavigationYamlParserDiagnosticsMaxDepthExceededFormatted(item: diagnostic.Arguments[0], maxDepth: diagnostic.Arguments[1]),
            NavigationDiagnosticKind.UnknownField => Strings.NavigationYamlParserDiagnosticsUnknownFieldFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.UnknownI18nResourceKey => Strings.NavigationYamlParserDiagnosticsUnknownI18NResourceKeyFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.UnknownIcon => Strings.NavigationYamlParserDiagnosticsUnknownIconFormatted(value: diagnostic.Arguments[0]),
            NavigationDiagnosticKind.UnknownPage => Strings.NavigationYamlParserDiagnosticsUnknownPageFormatted(value: diagnostic.Arguments[0]),
            _ => diagnostic.Message
        };
    }
}
