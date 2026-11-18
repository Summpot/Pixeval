// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia;
using Avalonia.Controls.Primitives;
using Pixeval.I18N;

namespace Pixeval.Controls;

public class PixevalBadge : TemplatedControl
{
    public static readonly StyledProperty<bool> UseSmallProperty =
        AvaloniaProperty.Register<PixevalBadge, bool>(nameof(UseSmall));

    public static readonly StyledProperty<BadgeMode> ModeProperty =
        AvaloniaProperty.Register<PixevalBadge, BadgeMode>(nameof(Mode));

    public static readonly DirectProperty<PixevalBadge, string> TextProperty =
        AvaloniaProperty.RegisterDirect<PixevalBadge, string>(nameof(Text), o => o.Text);

    static PixevalBadge()
    {
        ModeProperty.Changed.AddClassHandler<PixevalBadge>(static (control, e) =>
            control.UpdateFromMode((BadgeMode) e.NewValue!));
    }

    public PixevalBadge() => UpdateFromMode(Mode);

    public bool UseSmall
    {
        get => GetValue(UseSmallProperty);
        set => SetValue(UseSmallProperty, value);
    }

    public BadgeMode Mode
    {
        get => GetValue(ModeProperty);
        set => SetValue(ModeProperty, value);
    }

    public string Text
    {
        get;
        private set => SetAndRaise(TextProperty, ref field, value);
    } = "";

    /// <inheritdoc />
    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        UpdateFromMode(Mode);
    }

    private void UpdateFromMode(BadgeMode mode) => Text = mode switch
    {
        BadgeMode.Premium => "Premium",
        BadgeMode.Following => I18NManager.GetResource(MiscResources.PixevalBadge.Following),
        BadgeMode.Gif => "GIF",
        BadgeMode.R18 => "R18",
        BadgeMode.R18G => "R18G",
        BadgeMode.Ai => "AI",
        _ => "None"
    };
}
