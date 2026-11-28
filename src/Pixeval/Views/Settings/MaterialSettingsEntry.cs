// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Data;
using Avalonia.Data.Converters;
using Avalonia.Layout;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;

namespace Pixeval.Views.Settings;

internal static class MaterialSettingsEntry
{
    public static Control Create(ISettingsEntry entry)
    {
        if (entry is ClickableSettingsEntry action)
        {
            var row = CreateRow(action);
            row.InteractionMode = ListItemInteractionMode.Click;
            row.TrailingContent = new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(action.ActionIcon) };
            row.Click += (_, e) =>
            {
                if (ReferenceEquals(e.Source, row))
                    action.OnClicked(EventArgs.Empty);
            };
            return row;
        }

        if (SettingsEntryHelper.FactoryDictionary.TryGetFactory(entry.GetType(), out var factory))
            return factory(entry);

        if (entry is IMultiValuesSettingsEntry group)
            return CreateGroup(group);

        if (entry is not IReadOnlySingleValueSettingsEntry value)
            return SettingsEntryHelper.GetControl(entry);

        var label = CreateRow(value);
        var editor = CreateEditor(value);
        if (value is ISingleValueSettingsEntry<bool>)
        {
            label.TrailingContent = editor;
            return label;
        }

        editor.Margin = new Thickness(16, 0, 16, 8);
        return new StackPanel { Children = { label, editor } };
    }

    private static ListItem CreateRow(ISettingsEntry entry) => new()
    {
        Tag = entry.Token,
        [!ContentControl.ContentProperty] = CompiledBinding.Create<ISettingsEntry, string>(value => value.Header, entry),
        LeadingContent = new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(entry.Icon) },
        SupportingContent = SettingsEntryHelper.DescriptionControl(entry)
    };

    private static Control CreateGroup(IMultiValuesSettingsEntry group)
    {
        var fields = new StackPanel { Spacing = 4 };
        if (SettingsEntryHelper.DescriptionControl(group) is { } description)
            fields.Children.Add(new ContentControl { Content = description });

        var mainValue = (group as IMultiValuesWithMainValueSettingsEntry)?.MainValue;
        if (mainValue is not null)
            fields.Children.Add(CreateEditor(mainValue));

        var children = new StackPanel();
        foreach (var child in group.Entries)
            children.Children.Add(Create(child));
        if (mainValue is ISingleValueSettingsEntry<bool> toggle
            && SettingsEntryHelper.ValueFactoryDictionary.TryGetFactory(toggle.GetType(), out var mapping)
            && mapping(toggle).IsEnabledWithMainValue)
            children[!Control.IsEnabledProperty] = CompiledBinding.Create<ISingleValueSettingsEntry<bool>, bool>(
                entry => entry.Value, toggle);
        fields.Children.Add(children);

        return new Expander
        {
            Tag = group.Token,
            [!HeaderedContentControl.HeaderProperty] = CompiledBinding.Create<ISettingsEntry, string>(value => value.Header, group),
            Content = fields
        };
    }

    private static Control CreateEditor(IReadOnlySingleValueSettingsEntry value)
    {
        if (value is ISingleValueSettingsEntry<bool> flag)
        {
            var toggle = new ToggleSwitch { DataContext = flag };
            AutomationProperties.SetName(toggle, flag.Header);
            toggle[!ToggleButton.IsCheckedProperty] = CompiledBinding.Create<ISingleValueSettingsEntry<bool>, bool>(
                entry => entry.Value, flag, converter: NullableValueConverters.Bool, mode: BindingMode.TwoWay);
            return toggle;
        }

        if (value is IEnumSettingsEntry<object> { EnumItems.Count: 2 or 3 } choice)
        {
            var segments = new SingleChoiceSegmentedButtonRow { HorizontalAlignment = HorizontalAlignment.Left };
            AutomationProperties.SetName(segments, choice.Header);
            foreach (var option in choice.EnumItems)
            {
                var segment = new SegmentedButton { Content = option.Description };
                segment[!SegmentedButton.IsSelectedProperty] = CompiledBinding.Create<IEnumSettingsEntry<object>, object>(
                    entry => entry.Value, choice, converter: new FuncValueConverter<object, bool>(current => Equals(current, option.Value)));
                segment.Click += (_, _) => choice.Value = option.Value;
                segments.Items.Add(segment);
            }
            return segments;
        }

        var editor = SettingsEntryHelper.GetValueControl(value);
        AutomationProperties.SetName(editor, value.Header);
        return editor;
    }
}
