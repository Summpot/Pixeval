// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using AutoSettingsPage;
using FluentIcons.Common;
using MaterialSymbols;
using Pixeval.Attributes;
using Pixeval.Models.Settings;
using Pixeval.Utilities;

namespace Pixeval.Controls;

public record SymbolComboBoxItem(object Value, string Description, Symbol Symbol) : IReadOnlyStringPair<object>
{
    /// <inheritdoc />
    public MaterialSymbolCodepoint MaterialIcon => MaterialIconMap.FromLegacy(Symbol);

    public override string ToString() => Description;

    private static void RegisterValues<TEnum>()
        where TEnum : struct, Enum
    {
        var dict = new Dictionary<object, List<SymbolComboBoxItem>>();
        var fieldInfos = typeof(TEnum).GetFields(BindingFlags.Public | BindingFlags.Static);
        foreach (var fieldInfo in fieldInfos)
            foreach (var attribute in fieldInfo.GetCustomAttributes<LocalizedResourceAttribute>())
            {
                object? key = attribute.Key;
                key ??= typeof(TEnum);
                if (!dict.TryGetValue(key, out var list))
                    dict[key] = list = [];
                list.Add(new SymbolComboBoxItem(fieldInfo.GetValue(null)!, attribute.Resource, attribute.Symbol));
            }

        foreach (var (key, list) in dict)
            LocalSettingsEntryHelper.RegisteredAttach[key] = list;
    }

    public static IReadOnlyList<SymbolComboBoxItem> GetValues<TEnum>(object? key = null)
        where TEnum : struct, Enum
    {
        key ??= typeof(TEnum);

        if (LocalSettingsEntryHelper.RegisteredAttach.TryGetValue(key, out var value))
            return value;

        RegisterValues<TEnum>();

        return LocalSettingsEntryHelper.RegisteredAttach[key];
    }

    public static string GetResource<TEnum>(TEnum e, object? key = null)
        where TEnum : struct, Enum =>
        GetValues<TEnum>(key).First(t => t.Value.Equals(e)).Description;
}
