// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia.Controls;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;

namespace Pixeval.Views;

public class IconContentPage : ContentPage
{
    protected IconContentPage()
    {
        var tuple = AvaloniaHelper.GetPageHeader(GetType());
        Header = tuple.Header;
        Icon = new MaterialSymbol
        {
            Symbol = MaterialIconMap.FromLegacy(tuple.Symbol),
            Width = 16,
            Height = 16
        };
    }
}

public class IconNavigationPage : NavigationPage
{
    protected IconNavigationPage()
    {
        var tuple = AvaloniaHelper.GetPageHeader(GetType());
        Header = tuple.Header;
        Icon = new MaterialSymbol
        {
            Symbol = MaterialIconMap.FromLegacy(tuple.Symbol),
            Width = 16,
            Height = 16
        };
    }
}

public class IconTabbedPage : TabbedPage
{
    protected IconTabbedPage()
    {
        var tuple = AvaloniaHelper.GetPageHeader(GetType());
        Header = tuple.Header;
        Icon = new MaterialSymbol
        {
            Symbol = MaterialIconMap.FromLegacy(tuple.Symbol),
            Width = 16,
            Height = 16
        };
    }
}
