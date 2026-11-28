// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Windows.Input;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;

namespace Pixeval.Controls;

public sealed class ContentStateView : TemplatedControl
{
    public static readonly StyledProperty<bool> IsEmptyProperty =
        AvaloniaProperty.Register<ContentStateView, bool>(nameof(IsEmpty));
    public static readonly StyledProperty<bool> IsLoadingProperty =
        AvaloniaProperty.Register<ContentStateView, bool>(nameof(IsLoading));
    public static readonly StyledProperty<string?> ErrorMessageProperty =
        AvaloniaProperty.Register<ContentStateView, string?>(nameof(ErrorMessage));
    public static readonly StyledProperty<ICommand?> RetryCommandProperty =
        AvaloniaProperty.Register<ContentStateView, ICommand?>(nameof(RetryCommand));

    public bool IsEmpty
    {
        get => GetValue(IsEmptyProperty);
        set => SetValue(IsEmptyProperty, value);
    }

    public bool IsLoading
    {
        get => GetValue(IsLoadingProperty);
        set => SetValue(IsLoadingProperty, value);
    }

    public string? ErrorMessage
    {
        get => GetValue(ErrorMessageProperty);
        set => SetValue(ErrorMessageProperty, value);
    }

    public ICommand? RetryCommand
    {
        get => GetValue(RetryCommandProperty);
        set => SetValue(RetryCommandProperty, value);
    }

    protected override void OnPropertyChanged(AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property != ErrorMessageProperty && change.Property != IsLoadingProperty && change.Property != IsEmptyProperty)
            return;

        var failed = !string.IsNullOrWhiteSpace(ErrorMessage);
        PseudoClasses.Set(":error", failed);
        PseudoClasses.Set(":loading", !failed && IsLoading);
        PseudoClasses.Set(":empty", !failed && !IsLoading && IsEmpty);
    }
}
