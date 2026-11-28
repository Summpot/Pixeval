// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using Avalonia.Styling;
using Material3Expressive.Baseline;
using Material3Expressive.Foundation.Tokens;

namespace Pixeval.Common;

public sealed class CachedColorScheme : ColorScheme, ITokenSource
{
    private readonly Dictionary<(MaterialTokenKey, ThemeVariant?), object> _colors = [];

    public CachedColorScheme() => Changed += (_, _) => _colors.Clear();

    // Cache only this source's literal colors. Local resource overrides still resolve at the control.
    bool ITokenSource.TryGetToken(MaterialTokenKey key, ThemeVariant? theme, out object value)
    {
        if (_colors.TryGetValue((key, theme), out value!))
            return true;
        if (!TryGetToken(key, theme, out value))
            return false;
        _colors.Add((key, theme), value);
        return true;
    }
}
