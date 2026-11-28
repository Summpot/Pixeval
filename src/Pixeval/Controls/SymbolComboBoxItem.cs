// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using AutoSettingsPage;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Templates;
using Avalonia.Data;
using FluentIcons.Common;
using Pixeval.Attributes;
using Pixeval.Config;

namespace Pixeval.Controls;

public record SymbolComboBoxItem(object Value, string Text, Symbol Symbol) : IReadOnlyStringPair<object>, System.ComponentModel.INotifyPropertyChanged
{
    public MaterialSymbols.MaterialSymbolCodepoint MaterialIcon => MaterialIconMap.FromLegacy(Symbol);
    public string? ResourceKey { get; init; }
    private IDisposable? _languageSubscription;
    public void EnableLocalization() => _languageSubscription ??= AppLocalization.Instance.Subscribe(RefreshLocalization);
    public string Description => ResourceKey is null ? Text : Strings.GetString(ResourceKey);
    public event System.ComponentModel.PropertyChangedEventHandler? PropertyChanged;
    public void RefreshLocalization() => PropertyChanged?.Invoke(this, new System.ComponentModel.PropertyChangedEventArgs(nameof(Description)));
    /// <inheritdoc />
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
                list.Add(new SymbolComboBoxItem(fieldInfo.GetValue(null)!, "", attribute.Symbol) { ResourceKey = attribute.Resource });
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
