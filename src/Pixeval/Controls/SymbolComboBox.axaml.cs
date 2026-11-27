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

/// <summary>
/// 一个自定义 ComboBox。<br/>
/// <see cref="IconMode"/> 为 <c>true</c> 时：收起显示 SymbolIcon + 下拉箭头，展开每项显示 SymbolIcon + Description。<br/>
/// <see cref="IconMode"/> 为 <c>false</c> 时：收起显示 Description + 下拉箭头，展开每项只显示 Description。<br/>
/// 外部可通过 <see cref="SelectedValue"/> 直接拿到选中项的 Value。
/// </summary>
public class SymbolComboBox : TemplatedControl
{
    public static readonly StyledProperty<IReadOnlyList<SymbolComboBoxItem>?> ItemsSourceProperty =
        AvaloniaProperty.Register<SymbolComboBox, IReadOnlyList<SymbolComboBoxItem>?>(nameof(ItemsSource));

    public static readonly StyledProperty<int> SelectedIndexProperty =
        AvaloniaProperty.Register<SymbolComboBox, int>(nameof(SelectedIndex));

    public static readonly StyledProperty<bool> IconModeProperty =
        AvaloniaProperty.Register<SymbolComboBox, bool>(nameof(IconMode), true);

    public static readonly DirectProperty<SymbolComboBox, object?> SelectedValueProperty =
        AvaloniaProperty.RegisterDirect<SymbolComboBox, object?>(
            nameof(SelectedValue),
            o => o.SelectedValue,
            (o, v) => o.SelectedValue = v,
            defaultBindingMode: BindingMode.TwoWay);

    public static readonly StyledProperty<IDataTemplate?> IconItemTemplateProperty =
        AvaloniaProperty.Register<SymbolComboBox, IDataTemplate?>(nameof(IconItemTemplate));

    public static readonly StyledProperty<IDataTemplate?> IconSelectionBoxTemplateProperty =
        AvaloniaProperty.Register<SymbolComboBox, IDataTemplate?>(nameof(IconSelectionBoxTemplate));

    public static readonly StyledProperty<IDataTemplate?> TextItemTemplateProperty =
        AvaloniaProperty.Register<SymbolComboBox, IDataTemplate?>(nameof(TextItemTemplate));

    private ComboBox? _innerComboBox;
    private bool _isSynchronizingSelection;
    private bool _preferSelectedValue;

    /// <summary>
    /// 也需要继承<see cref="IList"/>才能正常使用
    /// </summary>
    public IReadOnlyList<SymbolComboBoxItem>? ItemsSource
    {
        get => GetValue(ItemsSourceProperty);
        set => SetValue(ItemsSourceProperty, value);
    }

    public int SelectedIndex
    {
        get => GetValue(SelectedIndexProperty);
        set => SetValue(SelectedIndexProperty, value);
    }

    /// <summary>
    /// 为 <c>true</c> 时显示图标模式，为 <c>false</c> 时显示文字模式
    /// </summary>
    public bool IconMode
    {
        get => GetValue(IconModeProperty);
        set => SetValue(IconModeProperty, value);
    }

    /// <summary>
    /// Icon 模式下拉项模板：左侧 SymbolIcon + 右侧 Description
    /// </summary>
    public IDataTemplate? IconItemTemplate
    {
        get => GetValue(IconItemTemplateProperty);
        set => SetValue(IconItemTemplateProperty, value);
    }

    /// <summary>
    /// Icon 模式收起状态模板：只显示 SymbolIcon
    /// </summary>
    public IDataTemplate? IconSelectionBoxTemplate
    {
        get => GetValue(IconSelectionBoxTemplateProperty);
        set => SetValue(IconSelectionBoxTemplateProperty, value);
    }

    /// <summary>
    /// Text 模式模板（下拉项和收起状态共用）：只显示 Description
    /// </summary>
    public IDataTemplate? TextItemTemplate
    {
        get => GetValue(TextItemTemplateProperty);
        set => SetValue(TextItemTemplateProperty, value);
    }

    public object? SelectedValue
    {
        get;
        set => SetAndRaise(SelectedValueProperty, ref field, value);
    }

    public T GetSelectedValue<T>()
    {
        if (SelectedValue is T t)
            return t;
        throw new InvalidOperationException();
    }

    /// <summary>
    /// 选中项变更时触发
    /// </summary>
    public event EventHandler<SymbolComboBox, EventArgs>? SelectionChanged;

    protected override void OnApplyTemplate(TemplateAppliedEventArgs e)
    {
        base.OnApplyTemplate(e);

        if (_innerComboBox is not null)
        {
            _innerComboBox.SelectionChanged -= OnInnerSelectionChanged;
        }

        _innerComboBox = e.NameScope.Find<ComboBox>("PART_ComboBox");
        if (_innerComboBox is not null)
        {
            _innerComboBox.SelectionChanged += OnInnerSelectionChanged;
            _innerComboBox.Classes.Set("text", !IconMode);
        }

        ApplySelection(SelectedIndex, SelectedValue, SelectedValue);
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);

        if (change.Property == IconModeProperty)
        {
            PseudoClasses.Set(":text", !IconMode);
            _innerComboBox?.Classes.Set("text", !IconMode);
        }
        if (_isSynchronizingSelection)
            return;

        if (change.Property == SelectedValueProperty)
        {
            _preferSelectedValue = true;
            ApplySelection(FindIndexByValue(SelectedValue), SelectedValue, InnerSelectedValue);
        }
        else if (change.Property == SelectedIndexProperty)
        {
            _preferSelectedValue = false;
            ApplySelection(SelectedIndex, ValueAt(SelectedIndex), InnerSelectedValue);
        }
        else if (change.Property == ItemsSourceProperty)
        {
            var index = _preferSelectedValue ? FindIndexByValue(SelectedValue) : SelectedIndex;
            var value = ValueAt(index);
            ApplySelection(value is null ? -1 : index, value, InnerSelectedValue);
        }
    }

    private void OnInnerSelectionChanged(object? sender, SelectionChangedEventArgs e)
    {
        if (_isSynchronizingSelection || _innerComboBox is null || e.Source != _innerComboBox)
            return;

        _preferSelectedValue = true;
        ApplySelection(_innerComboBox.SelectedIndex, InnerSelectedValue, SelectedValue);
    }

    private object? InnerSelectedValue => (_innerComboBox?.SelectedItem as SymbolComboBoxItem)?.Value;

    private object? ValueAt(int index) =>
        ItemsSource is { } items && index >= 0 && index < items.Count ? items[index].Value : null;

    private void ApplySelection(int index, object? value, object? previousValue)
    {
        // Replacing the options clears Avalonia's inner selection synchronously.
        // Publish only the final choice after its new item and index are in place.
        _isSynchronizingSelection = true;
        try
        {
            if (_innerComboBox is { } inner)
            {
                if (!ReferenceEquals(inner.ItemsSource, ItemsSource))
                    inner.ItemsSource = ItemsSource;
                inner.SelectedIndex = index;
            }
            SetCurrentValue(SelectedIndexProperty, index);
            SelectedValue = value;
        }
        finally
        {
            _isSynchronizingSelection = false;
        }

        if (IsLoaded && !Equals(previousValue, InnerSelectedValue))
            SelectionChanged?.Invoke(this, EventArgs.Empty);
    }

    private int FindIndexByValue(object? value)
    {
        if (ItemsSource is null)
            return -1;

        for (var i = 0; i < ItemsSource.Count; i++)
            if (Equals(ItemsSource[i].Value, value))
                return i;

        return -1;
    }
}
