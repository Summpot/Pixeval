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
using Pixeval.Pixiv;
using Material3Expressive.Components;
using Pixeval.Utilities;

namespace Pixeval.Views.Works;

public partial class TagSelector : UserControl
{
    public event EventHandler<TagSelector, (bool isPrivate, IReadOnlyList<string> tags)>? TagsSelected;

    public SimpleWorkKind WorkKind { get; init; } = SimpleWorkKind.Illustration;

    public long WorkId { get; init; }

    private readonly Dictionary<string, SelectableChip> _chips = new(StringComparer.Ordinal);
    private readonly List<SelectableChip> _selected = [];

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
        Select(GetOrAddChip(name, typed: true));
        TagName.Clear();
    }

    private SelectableChip GetOrAddChip(string name, bool typed = false)
    {
        if (_chips.TryGetValue(name, out var existing))
            return existing;

        SelectableChip chip = typed ? new InputChip { TrailingIcon = new Material3Expressive.Foundation.Rendering.MaterialSymbol
            { Symbol = MaterialSymbols.MaterialSymbolCodepoint.Close } } : new FilterChip();
        chip.Content = name;
        chip.Click += ToggleTag;
        _chips.Add(name, chip);
        Tags.Children.Add(chip);
        return chip;
    }

    private void ToggleTag(object? sender, RoutedEventArgs e)
    {
        if (sender is not SelectableChip chip)
            return;
        if (_selected.Remove(chip))
            Deselect(chip);
        else
            Select(chip);
    }

    private void Deselect(SelectableChip chip)
    {
        chip.IsSelected = false;
        if (chip is InputChip)
        {
            _chips.Remove((string)chip.Content!);
            Tags.Children.Remove(chip);
        }
    }

    private void Select(SelectableChip chip)
    {
        if (chip.IsSelected)
            return;
        if (_selected.Count == 10)
        {
            Deselect(_selected[0]);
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
            var client = this.GetRequiredUiService<MakoClient>();
            if (WorkId == 0)
            {
                var userId = this.GetRequiredUiService<IUserSessionService>().CurrentUserId;
                if (userId <= 0) return;
                var publicTags = client.GetBookmarkTagsAsync(userId, WorkKind, PrivacyRestrict.Public, token);
                var privateTags = client.GetBookmarkTagsAsync(userId, WorkKind, PrivacyRestrict.Private, token);
                var groups = await Task.WhenAll(publicTags, privateTags);
                token.ThrowIfCancellationRequested();
                foreach (var tag in groups.SelectMany(group => group))
                    GetOrAddChip(tag.Name);
            }
            else
            {
                var detail = await client.GetBookmarkDetailUnifiedAsync(WorkKind, WorkId, token);
                token.ThrowIfCancellationRequested();
                PrivateChip.IsSelected = detail.Restrict == PrivacyRestrict.Private;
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
