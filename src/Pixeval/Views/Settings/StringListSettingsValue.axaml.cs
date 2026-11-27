// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.ObjectModel;
using System.Linq;
using System.Net;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Material3Expressive.Components;
using Pixeval.I18N;
using Pixeval.Utilities;

namespace Pixeval.Views.Settings;

public enum StringListKind { Text, Font, Address }

public partial class StringListSettingsValue : StackPanel, IEntryControl<ISingleValueSettingsEntry<ObservableCollection<string>>>
{
    private readonly StringListKind _kind;
    private ObservableCollection<string>? Values => (DataContext as ISingleValueSettingsEntry<ObservableCollection<string>>)?.Value;
    public ISingleValueSettingsEntry<ObservableCollection<string>> Entry { set => DataContext = value; }

    public static readonly FuncValueConverter<string?, string> RemoveLabel =
        new(value => $"{I18NManager.GetResource(DownloadPageResources.DeleteButton.Label)} {value}");

    public StringListSettingsValue() : this(StringListKind.Text) { }

    public StringListSettingsValue(StringListKind kind)
    {
        _kind = kind;
        InitializeComponent();
        if (kind == StringListKind.Font)
        {
            FontPicker.ItemsSource = FontManager.Current.SystemFonts.Where(FontFamilyHelper.IsUsable).ToArray();
            FontPicker.IsVisible = true;
        }

        DataContextChanged += (_, _) => Input.Clear();
        Input.TextChanged += (_, _) => OnTextEdited();
        if (kind == StringListKind.Address)
            Chips.ItemsView.CollectionChanged += (_, _) => ValidateAddress();
    }

    private void OnTextEdited()
    {
        if (_kind == StringListKind.Address)
        {
            ValidateAddress();
            return;
        }

        var text = Input.Text ?? "";
        var separator = text.LastIndexOf(',');
        if (separator < 0 || Values is not { } values)
            return;

        foreach (var item in text[..separator].Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries))
            Append(values, item);
        Input.Text = text[(separator + 1)..];
        Input.CaretIndex = Input.Text.Length;
    }

    private void ValidateAddress()
    {
        var text = Input.Text?.Trim();
        string? error = null;
        if (!string.IsNullOrEmpty(text))
        {
            if (!IPAddress.TryParse(text, out var address))
                error = I18NManager.GetResource(IPListInputResources.InvalidIPFormat);
            else if (Values?.Any(existing => IPAddress.TryParse(existing, out var ip) && ip.Equals(address)) == true)
                error = I18NManager.GetResource(IPListInputResources.DuplicatesWithExistingIP);
        }

        MaterialTextField.SetIsError(Input, error is not null);
        MaterialTextField.SetErrorMessage(Input, error ?? "");
        MaterialTextField.SetSupportingText(Input, error);
    }

    private void OnInputKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            CommitInput();
            e.Handled = true;
        }
    }

    private void OnAdd(object? sender, RoutedEventArgs e) => CommitInput();

    private void CommitInput()
    {
        if (Values is not { } values)
            return;

        OnTextEdited();
        if (Input.Text?.Trim() is not { Length: > 0 } text)
            return;

        if (_kind == StringListKind.Address)
        {
            if (MaterialTextField.GetIsError(Input) || !IPAddress.TryParse(text, out var address))
                return;
            text = address.ToString();
        }

        Append(values, text);
        Input.Clear();
    }

    private static void Append(ObservableCollection<string> values, string text)
    {
        if (!values.Contains(text))
            values.Add(text);
    }

    private void OnFontSelected(object? sender, SelectionChangedEventArgs e)
    {
        if (FontPicker.SelectedItem is FontFamily font && Values is { } values)
        {
            Append(values, font.Name);
            FontPicker.SelectedItem = null;
        }
    }

    private void OnRemove(object? sender, RoutedEventArgs e)
    {
        if (sender is InputChip { Content: string text })
            Values?.Remove(text);
    }
}
