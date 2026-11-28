// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia;
using Avalonia.Controls;

namespace Pixeval.Controls;

public enum StatusSeverity
{
    Info,
    Success,
    Warning,
    Error
}

public partial class StatusCard : UserControl
{
    public static readonly StyledProperty<StatusSeverity> SeverityProperty =
        AvaloniaProperty.Register<StatusCard, StatusSeverity>(nameof(Severity));

    public static readonly StyledProperty<string?> TextProperty =
        AvaloniaProperty.Register<StatusCard, string?>(nameof(Text));

    public StatusCard() => InitializeComponent();

    public StatusSeverity Severity
    {
        get => GetValue(SeverityProperty);
        set => SetValue(SeverityProperty, value);
    }

    public string? Text
    {
        get => GetValue(TextProperty);
        set => SetValue(TextProperty, value);
    }
}
