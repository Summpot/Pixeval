// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia.Controls;
using Material3Expressive.Foundation.Rendering;
using Pixeval.Utilities;

namespace Pixeval.Views.Shell;

public class IconContentPage : ContentPage
{
    protected IconContentPage()
    {
        PagePresentation.Initialize(this);
    }
}

public class IconNavigationPage : NavigationPage
{
    protected IconNavigationPage()
    {
        PagePresentation.Initialize(this);
    }
}

public class IconTabbedPage : TabbedPage
{
    protected IconTabbedPage()
    {
        PagePresentation.Initialize(this);
    }
}

internal static class PagePresentation
{
    public static void Initialize(Page page)
    {
        var tuple = AvaloniaHelper.GetPageHeader(page.GetType());
        page.Header = tuple.Header;
        var previousHeader = tuple.Header;
        var localization = AppLocalization.Instance.Subscribe(() =>
        {
            if (!page.CheckAccess())
                return;
            var translated = AvaloniaHelper.GetPageHeader(page.GetType()).Header;
            if (Equals(page.Header, previousHeader))
                page.Header = translated;
            previousHeader = translated;
        });
        ViewModelDisposal.Register(page, localization);
        page.Icon = new MaterialSymbol
        {
            Symbol = MaterialIconMap.FromLegacy(tuple.Symbol),
            Width = 16,
            Height = 16
        };
    }
}
