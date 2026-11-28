// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections;
using System.Linq;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Data;
using Avalonia.Controls;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;

namespace Pixeval.Controls;

public partial class EntryFilterMenu : UserControl
{
    public EntryFilterMenu() => InitializeComponent();

    public static readonly StyledProperty<string?> LabelProperty =
        AvaloniaProperty.Register<EntryFilterMenu, string?>(nameof(Label));
    public static readonly StyledProperty<IEnumerable> ItemsSourceProperty =
        AvaloniaProperty.Register<EntryFilterMenu, IEnumerable>(nameof(ItemsSource), Array.Empty<object>());
    public static readonly StyledProperty<object?> SelectedValueProperty =
        AvaloniaProperty.Register<EntryFilterMenu, object?>(nameof(SelectedValue), defaultBindingMode: BindingMode.TwoWay);

    public string? Label { get => GetValue(LabelProperty); set => SetValue(LabelProperty, value); }
    public IEnumerable ItemsSource { get => GetValue(ItemsSourceProperty); set => SetValue(ItemsSourceProperty, value); }
    public object? SelectedValue { get => GetValue(SelectedValueProperty); set => SetValue(SelectedValueProperty, value); }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == LabelProperty)
        {
            AutomationProperties.SetName(Field, Label);
            AutomationProperties.SetName(Segments, Label);
            MaterialTextField.SetLabel(Field, Label);
        }
        else if (change.Property == ItemsSourceProperty)
        {
            var options = ItemsSource.Cast<object>().ToArray();
            var segmented = options.Length is 2 or 3 &&
                ValueOf(options[0]) is Mako.Global.Enum.SimpleWorkType or Mako.Global.Enum.PrivacyPolicy or Mako.Global.Enum.WorkType;
            Segments.Items.Clear();
            Segments.IsVisible = segmented;
            Picker.IsVisible = !segmented;
            if (segmented)
            {
                foreach (var option in options)
                {
                    var item = new SegmentedButton { Content = option.ToString(), Tag = ValueOf(option) };
                    item.Click += (_, _) => SetCurrentValue(SelectedValueProperty, item.Tag);
                    Segments.Items.Add(item);
                }
            }
            if (!options.Any(option => Equals(ValueOf(option), SelectedValue)))
                SetCurrentValue(SelectedValueProperty, ValueOf(options.FirstOrDefault()));
            UpdateSelection();
            if (Picker.IsExpanded)
                PopulateChoices();
        }
        else if (change.Property == SelectedValueProperty)
        {
            UpdateSelection();
            if (IsLoaded)
                SelectionChanged?.Invoke(this, EventArgs.Empty);
        }
    }

    private void UpdateSelection()
    {
        Field.Text = ItemsSource.Cast<object>().FirstOrDefault(option => Equals(ValueOf(option), SelectedValue))?.ToString();
        foreach (var segment in Segments.Items.OfType<SegmentedButton>())
            segment.IsSelected = Equals(segment.Tag, SelectedValue);
    }

    public T GetSelectedValue<T>() => (T)SelectedValue!;

    public event EventHandler<EntryFilterMenu, EventArgs>? SelectionChanged;

    private static object? ValueOf(object? option) => option is SymbolComboBoxItem choice ? choice.Value : option;

    private void OnExpandedChangeRequested(object? sender, ExpandedChangeRequestedEventArgs e)
    {
        if (e.Expanded)
            PopulateChoices();
        Picker.IsExpanded = e.Expanded;
    }

    private void PopulateChoices()
    {
        Choices.Items.Clear();
        foreach (var option in ItemsSource)
        {
            var item = new SelectableDropdownMenuItem
            {
                Content = option.ToString(),
                IsSelected = Equals(ValueOf(option), SelectedValue)
            };
            if (option is SymbolComboBoxItem choice)
                item.LeadingIcon = new MaterialSymbol { Symbol = choice.MaterialIcon };
            item.Click += (_, _) =>
            {
                Picker.IsExpanded = false;
                SetCurrentValue(SelectedValueProperty, ValueOf(option));
            };
            Choices.Items.Add(item);
        }
    }
}
