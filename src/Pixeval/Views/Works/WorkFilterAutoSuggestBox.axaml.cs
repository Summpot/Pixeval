// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Linq;
using Avalonia.Controls;
using Avalonia;
using Avalonia.Input;
using Avalonia.Interactivity;
using Pixeval.Filters;

namespace Pixeval.Views.Works;

public sealed class WorkFilterSearchRequestedEventArgs(string? text, int caretIndex) : EventArgs
{
    public string? Text { get; } = text;

    public int CaretIndex { get; } = caretIndex;
}

public partial class WorkFilterAutoSuggestBox : UserControl
{
    public WorkFilterAutoSuggestBox()
    {
        InitializeComponent();
        Field.AddHandler(KeyDownEvent, OnFieldKeyDown, RoutingStrategies.Tunnel);
        Field.PropertyChanged += (_, e) =>
        {
            if (e.Property == TextBox.CaretIndexProperty && Field.IsFocused && SuggestionsPopup.IsOpen)
                RefreshCompletions();
        };
        PropertyChanged += (_, change) =>
        {
            if (change.Property == IsVisibleProperty && !IsVisible)
                SuggestionsPopup.IsOpen = false;
        };
        DetachedFromVisualTree += (_, _) => SuggestionsPopup.IsOpen = false;
        TabPagePresenter.ObserveActivity(this, null, () => SuggestionsPopup.IsOpen = false);
    }

    private IDisposable? _languageSubscription;

    protected override void OnLoaded(RoutedEventArgs e)
    {
        base.OnLoaded(e);
        _languageSubscription ??= AppLocalization.Instance.Subscribe(() => RefreshCompletions());
        RefreshCompletions();
    }

    protected override void OnUnloaded(RoutedEventArgs e)
    {
        _languageSubscription?.Dispose();
        _languageSubscription = null;
        base.OnUnloaded(e);
    }

    public string? Text
    {
        get => Field.Text;
        set => Field.Text = value;
    }

    public int CaretIndex => int.Clamp(Field.CaretIndex, 0, Text?.Length ?? 0);

    public Func<string?, int, FilterAnalysisResult>? Analyze { get; set; }

    public event EventHandler<WorkFilterSearchRequestedEventArgs>? SearchRequested;

    public void RefreshCompletions(FilterAnalysisResult? analysis = null)
    {
        var source = Text ?? "";
        var selected = Suggestions.SelectedItem;
        var items = (analysis ?? Analyze?.Invoke(source, CaretIndex))?.Completions
            .Where(item => item.IsHintOnly || item.CompletedText != source).ToArray() ?? [];
        Suggestions.ItemsSource = items;
        Suggestions.SelectedIndex = Array.FindIndex(items, item => Equals(item, selected));
        SuggestionsPopup.IsOpen = Field.IsFocused && items.Length > 0;
    }

    public void HighlightDiagnostic(FilterTextSpan span)
    {
        var textBox = Field;

        var textLength = Text?.Length ?? 0;
        var start = int.Clamp(span.Start, 0, textLength);
        var end = int.Clamp(span.End(), start, textLength);
        if (start == end && start < textLength)
            ++end;

        _ = textBox.Focus();
        // Setting CaretIndex collapses the selection in Avalonia. Position it first,
        // then apply the diagnostic range so the highlighted text stays selected.
        textBox.CaretIndex = end;
        textBox.SelectionStart = start;
        textBox.SelectionEnd = end;
    }

    public void ClearSelection()
    {
        var textBox = Field;

        var caret = int.Clamp(textBox.CaretIndex, 0, Text?.Length ?? 0);
        textBox.SelectionStart = caret;
        textBox.SelectionEnd = caret;
    }

    private string? _committedText;

    private void OnFieldKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Handled)
            return;
        if (SuggestionsPopup.IsOpen && e.Key is Key.Tab or Key.Down or Key.Up && Suggestions.ItemCount > 0)
        {
            var step = e.Key == Key.Up || (e.Key == Key.Tab && e.KeyModifiers.HasFlag(KeyModifiers.Shift)) ? -1 : 1;
            var index = Suggestions.SelectedIndex;
            Suggestions.SelectedIndex = index < 0 && step < 0 ? Suggestions.ItemCount - 1
                : (index + Suggestions.ItemCount + step) % Suggestions.ItemCount;
        }
        else if (SuggestionsPopup.IsOpen && e.Key == Key.Escape)
            SuggestionsPopup.IsOpen = false;
        else if (e.Key == Key.Enter)
        {
            if (SuggestionsPopup.IsOpen && Suggestions.SelectedItem is FilterCompletionItem item)
                Commit(item);
            else
                SearchRequested?.Invoke(this, new(Text, CaretIndex));
        }
        else
            return;
        e.Handled = true;
    }

    private void OnChoose(object? sender, RoutedEventArgs e)
    {
        if (sender is Control { DataContext: FilterCompletionItem item })
            Commit(item);
    }

    private void Commit(FilterCompletionItem item)
    {
        SuggestionsPopup.IsOpen = false;
        Suggestions.SelectedIndex = -1;
        Field.Focus();
        if (!item.IsHintOnly)
        {
            _committedText = Text = item.CompletedText;
            Field.CaretIndex = item.CompletedText.Length;
        }
    }

    private void OnTextChanged(object? sender, TextChangedEventArgs e)
    {
        if (Text != _committedText)
            RefreshCompletions();
        _committedText = null;
    }

    private void OnTapped(object? sender, TappedEventArgs e) => RefreshCompletions();

}
