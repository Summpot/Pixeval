// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia;
using Avalonia.Controls;
using Avalonia.Media;
using Avalonia.Media.Immutable;
using Material3Expressive.Foundation.Tokens;

namespace Pixeval.Utilities;

internal static class MaterialBrush
{
    // Color scheme roles are stored as colors. Editors and text runs consume brushes.
    public static IBrush Resolve(StyledElement owner, MaterialTokenKey role) =>
        owner.TryFindResource(role, owner.ActualThemeVariant, out var value) && value is Color color
            ? new ImmutableSolidColorBrush(color)
            : owner is Control control ? control.GetValue(TextBlock.ForegroundProperty) ?? Brushes.Transparent : Brushes.Transparent;
}
