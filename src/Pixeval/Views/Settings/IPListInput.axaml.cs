// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.ObjectModel;
using System.ComponentModel;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Interactivity;
using Avalonia.VisualTree;
using Pixeval.I18N;

namespace Pixeval.Views.Settings;

public partial class IPListInput : StackPanel, IEntryControl<ISingleValueSettingsEntry<ObservableCollection<string>>>
{
    private INotifyPropertyChanged? _entryNotifier;

    /// <summary>
    /// Formats a localized accessible label for the add-IP action.
    /// </summary>
    public static FuncValueConverter<string?, string> AddLabelConverter { get; } = new(static placeholder =>
    {
        var action = I18NManager.GetResource(ContentDialogResources.OkButtonContent);
        return string.IsNullOrWhiteSpace(placeholder) ? action : $"{action} {placeholder}";
    });

    /// <summary>
    /// Formats a localized accessible label for removing a specific IP address.
    /// </summary>
    public static FuncValueConverter<string?, string> RemoveLabelConverter { get; } = new(static ip =>
    {
        var action = I18NManager.GetResource(DownloadPageResources.DeleteButton.Label);
        return string.IsNullOrWhiteSpace(ip) ? action : $"{action} {ip}";
    });

    /// <inheritdoc />
    public ISingleValueSettingsEntry<ObservableCollection<string>> Entry { set => DataContext = value; }

    public IPListInput()
    {
        InitializeComponent();
        IPBox.PropertyChanged += (_, e) =>
        {
            if (e.Property == Pixeval.Controls.IPBox.TextProperty)
                DuplicatesInfoBar.IsVisible = false;
        };
        DataContextChanged += OnDataContextChanged;
    }

    /// <inheritdoc />
    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        AttachEntryNotifier(DataContext as INotifyPropertyChanged);
    }

    /// <inheritdoc />
    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        AttachEntryNotifier(null);
        base.OnDetachedFromVisualTree(e);
    }

    private void OnDataContextChanged(object? sender, EventArgs e)
    {
        DuplicatesInfoBar.IsVisible = false;
        AttachEntryNotifier(this.IsAttachedToVisualTree() ? DataContext as INotifyPropertyChanged : null);
    }

    private void AttachEntryNotifier(INotifyPropertyChanged? notifier)
    {
        if (ReferenceEquals(_entryNotifier, notifier))
            return;

        if (_entryNotifier is not null)
            _entryNotifier.PropertyChanged -= EntryOnPropertyChanged;

        _entryNotifier = notifier;
        if (_entryNotifier is not null)
            _entryNotifier.PropertyChanged += EntryOnPropertyChanged;
    }

    private void EntryOnPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is null or nameof(ISingleValueSettingsEntry<ObservableCollection<string>>.Value))
            DuplicatesInfoBar.IsVisible = false;
    }

    private void AddButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (DataContext is not ISingleValueSettingsEntry<ObservableCollection<string>> entry || IPBox.IPAddress is not { } ip)
            return;
        var value = ip.ToString();
        if (entry.Value.Contains(value))
        {
            DuplicatesInfoBar.IsVisible = true;
            return;
        }
        DuplicatesInfoBar.IsVisible = false;
        entry.Value.Add(value);
    }

    private void RemoveButton_OnClick(object? sender, RoutedEventArgs e)
    {
        if (DataContext is ISingleValueSettingsEntry<ObservableCollection<string>> entry
            && sender is Control { DataContext: string s }
            && entry.Value.Remove(s))
            DuplicatesInfoBar.IsVisible = false;
    }
}
