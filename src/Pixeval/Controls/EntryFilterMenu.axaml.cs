// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections;
using System.Linq;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;

namespace Pixeval.Controls;

public partial class EntryFilterMenu : UserControl
{
    public EntryFilterMenu() => InitializeComponent();

    public static readonly StyledProperty<string?> LabelProperty =
        AvaloniaProperty.Register<EntryFilterMenu, string?>(nameof(Label));

    public string? Label
    {
        get => GetValue(LabelProperty);
        set => SetValue(LabelProperty, value);
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == LabelProperty && Field is { } field)
        {
            AutomationProperties.SetName(field, Label);
            MaterialTextField.SetLabel(field, Label);
        }
    }

    public IEnumerable ItemsSource
    {
        get;
        set
        {
            field = value;
            var options = value.Cast<object>();
            var current = options.FirstOrDefault(option => Equals(ValueOf(option), SelectedValue));
            SelectedValue = ValueOf(current ?? options.FirstOrDefault());
            if (Picker.IsExpanded)
                PopulateChoices();
        }
    } = Array.Empty<object>();

    public object? SelectedValue
    {
        get;
        set
        {
            var changed = !Equals(field, value);
            field = value;
            Field.Text = ItemsSource.Cast<object>().FirstOrDefault(option => Equals(ValueOf(option), value))?.ToString();
            if (changed && IsLoaded)
                SelectionChanged?.Invoke(this, EventArgs.Empty);
        }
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
                SelectedValue = ValueOf(option);
            };
            Choices.Items.Add(item);
        }
    }
}
