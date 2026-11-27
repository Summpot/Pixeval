// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using System.Diagnostics;
using System.Net;
using System.Text.RegularExpressions;
using AutoSettingsPage.Avalonia;
using AutoSettingsPage.Models;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Media;
using FluentIcons.Avalonia;
using FluentIcons.Common;
using Mako.Model;
using Material3Expressive.Foundation.Rendering;
using MaterialSymbols;
using Misaki;
using Pixeval.Controls;
using Pixeval.Utilities;

namespace Pixeval.Views.Converters;

public static partial class PixevalConverters
{
    public static readonly NumberEllipsisConverter NumberEllipsis = NumberEllipsisConverter.Instance;

    public static readonly DateTimeShortDateConverter DateTimeShortDate = DateTimeShortDateConverter.Instance;

    public static readonly FuncValueConverter<object, object> DebugHelper = new(i =>
    {
        Debugger.Break();
        return i!;
    });

    public static readonly FuncValueConverter<int, int> PlusOne = new(i => i + 1);

    public static readonly FuncValueConverter<int, string> IntToString = new(value => value.ToString());

    public static readonly FuncValueConverter<bool, IconVariant> BoolToIconVariant = new(value => value ? IconVariant.Color : IconVariant.Regular);

    public static readonly FuncValueConverter<HeartButtonState, bool> IsBookmarked = new(value => (value & HeartButtonState.Checked) != 0);

    public static readonly FuncValueConverter<HeartButtonState, IconVariant> StateToIconVariant = new(value => value switch
    {
        _ when (value & HeartButtonState.Pending) is not 0 => IconVariant.Filled,
        HeartButtonState.Checked => IconVariant.Color,
        _ => IconVariant.Regular
    });

    public static readonly FuncValueConverter<double, AspectRatio> ToAspectRatio = new(value => value);

    public static readonly EitherConverter EitherConverter = EitherConverter.Instance;

    public static readonly FuncValueConverter<ISettingsEntry, Control?> SettingsEntryConverter = new(value => value is null ? null : SettingsEntryHelper.GetControl(value));

    public static readonly FuncValueConverter<SafeRating, string?> SafeRatingLabel = new(value =>
        value switch
        {
            { IsR18G: true } => "R18G",
            { IsR18: true } => "R18",
            _ => null
        });

    public static readonly FuncValueConverter<XRestrict, string?> RestrictLabel = new(value =>
        value switch
        {
            XRestrict.R18G => "R18G",
            XRestrict.R18 => "R18",
            _ => null
        });

    public static readonly StringFormatConverter StringFormatConverter = StringFormatConverter.Instance;

    public static readonly FuncValueConverter<IReadOnlyCollection<IImageFrame>, string?> ImagePickClosestConverter = new(value => value?.PickClosest(50, 50)?.ImageUri.OriginalString);

    public static readonly FuncValueConverter<string?, string?> HtmlToPlainText = new(value =>
        value is null
            ? null
            : WebUtility.HtmlDecode(HtmlTagRegex.Replace(LineBreakRegex.Replace(value, "\n"), "")));

    public static readonly FuncValueConverter<Symbol, SymbolIcon> SymbolIconConverter =
        new(value => new SymbolIcon { Symbol = value });

    public static readonly FuncValueConverter<Symbol, MaterialSymbol> SettingsIconConverter =
        new(value => new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(value) });

    public static readonly FuncValueConverter<MaterialSymbolCodepoint, MaterialSymbol> MaterialIconConverter =
        new(value => new MaterialSymbol { Symbol = value });

    public static readonly FuncValueConverter<string, FontFamily?> FontFamilyConverter = new(static font => FontFamilyHelper.Create(font));

    public static readonly FuncValueConverter<uint, IBrush?> OptionalColorToBrush = new(static value =>
    {
        var color = Color.FromUInt32(value);
        return color.A is 0 ? null : new SolidColorBrush(color);
    });

    [GeneratedRegex("<br\\s*/?>", RegexOptions.IgnoreCase)]
    private static partial Regex LineBreakRegex { get; }

    [GeneratedRegex("<[^>]+>")]
    private static partial Regex HtmlTagRegex { get; }
}
