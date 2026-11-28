// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

namespace Pixeval.Services.Core;

public sealed class NavigationMenuDocument(string text)
{
    public event System.Action? Changed;

    public string Text
    {
        get;
        set
        {
            if (field == value)
                return;
            field = value;
            Changed?.Invoke();
        }
    } = text;
}
