// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Mako.Global.Enum;
using Material3Expressive.Components;
using Pixeval.Utilities;

namespace Pixeval.Views.Work;

public partial class TagSelector : UserControl
{
    public event EventHandler<TagSelector, (bool isPrivate, IReadOnlyList<string> tags)>? TagsSelected;

    public SimpleWorkType WorkType { get; init; }

    public long WorkId { get; init; }

    private readonly Dictionary<string, FilterChip> _chips = new(StringComparer.Ordinal);
    private readonly List<FilterChip> _selected = [];

    public static readonly DirectProperty<TagSelector, bool> IsLoadingProperty =
        AvaloniaProperty.RegisterDirect<TagSelector, bool>(nameof(IsLoading), t => t.IsLoading, (t, v) => t.IsLoading = v);

    public bool IsLoading
    {
        get;
        set => SetAndRaise(IsLoadingProperty, ref field, value);
    }

    public TagSelector() => InitializeComponent();

    private void TogglePrivacy(object? sender, RoutedEventArgs e) => PrivateChip.IsSelected = !PrivateChip.IsSelected;

    private void OnConfirmClick(object? sender, RoutedEventArgs e) =>
        TagsSelected?.Invoke(this, (PrivateChip.IsSelected, [.. _selected.Select(chip => (string) chip.Content!)]));

    private void OnTagKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            AddTypedTag(sender, e);
            e.Handled = true;
        }
    }

    private void AddTypedTag(object? sender, RoutedEventArgs e)
    {
        if (TagName.Text?.Trim() is not { Length: > 0 } name)
            return;
        Select(GetOrAddChip(name));
        TagName.Clear();
    }

    private FilterChip GetOrAddChip(string name)
    {
        if (_chips.TryGetValue(name, out var existing))
            return existing;

        var chip = new FilterChip { Content = name };
        chip.Click += ToggleTag;
        _chips.Add(name, chip);
        Tags.Children.Add(chip);
        return chip;
    }

    private void ToggleTag(object? sender, RoutedEventArgs e)
    {
        if (sender is not FilterChip chip)
            return;
        if (_selected.Remove(chip))
            chip.IsSelected = false;
        else
            Select(chip);
    }

    private void Select(FilterChip chip)
    {
        if (chip.IsSelected)
            return;
        if (_selected.Count == 10)
        {
            _selected[0].IsSelected = false;
            _selected.RemoveAt(0);
        }
        chip.IsSelected = true;
        _selected.Add(chip);
    }

    public async Task ResetSourceAsync(CancellationToken token = default)
    {
        if (IsLoading)
            return;

        IsLoading = true;
        _selected.Clear();
        _chips.Clear();
        Tags.Children.Clear();
        TagName.Clear();
        PrivateChip.IsSelected = false;
        try
        {
            var client = App.AppViewModel.MakoClient;
            if (WorkId == 0)
            {
                var publicTags = client.WorkBookmarkTags(WorkType, PixevalSettings.MyId, PrivacyPolicy.Public).ToListAsync(token).AsTask();
                var privateTags = client.WorkBookmarkTags(WorkType, PixevalSettings.MyId, PrivacyPolicy.Private).ToListAsync(token).AsTask();
                var groups = await Task.WhenAll(publicTags, privateTags);
                token.ThrowIfCancellationRequested();
                foreach (var tag in groups.SelectMany(group => group))
                    GetOrAddChip(tag.Name);
            }
            else
            {
                var detail = await client.GetWorkBookmarkDetailAsync(WorkType, WorkId, token);
                token.ThrowIfCancellationRequested();
                PrivateChip.IsSelected = detail.Restrict == PrivacyPolicy.Private;
                foreach (var tag in detail.Tags)
                {
                    var chip = GetOrAddChip(tag.Name);
                    if (tag.IsRegistered)
                        Select(chip);
                }
            }
        }
        finally
        {
            IsLoading = false;
        }
    }
}
