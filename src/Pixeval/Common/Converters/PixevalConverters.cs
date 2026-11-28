// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using System.Net;
using System.Text.RegularExpressions;
using AutoSettingsPage.Models;
using Avalonia.Controls;
using Avalonia.Data.Converters;
using Avalonia.Media;
using FluentIcons.Common;
using Pixeval.Mako;
using Material3Expressive.Foundation.Rendering;
using MaterialSymbols;
using Pixeval.Controls;
using Pixeval.Utilities;
using Pixeval.Views.Settings;

namespace Pixeval.Common.Converters;

public static partial class PixevalConverters
{
    public static readonly NumberEllipsisConverter NumberEllipsis = NumberEllipsisConverter.Instance;

    public static readonly DateTimeShortDateConverter DateTimeShortDate = DateTimeShortDateConverter.Instance;

    public static readonly FuncValueConverter<int, int> PlusOne = new(i => i + 1);

    public static readonly FuncValueConverter<int, string> IntToString = new(value => value.ToString());

    public static readonly FuncValueConverter<bool, double> BooleanIconFill = new(value => value ? 1d : 0d);

    public static readonly FuncValueConverter<HeartButtonState, bool> IsBookmarked = new(value => (value & HeartButtonState.Checked) != 0);

    public static readonly FuncValueConverter<HeartButtonState, double> BookmarkIconFill = new(value => value switch
    {
        _ when (value & HeartButtonState.Pending) is not 0 => 0.5d,
        HeartButtonState.Checked => 1d,
        _ => 0d
    });

    public static readonly FuncValueConverter<double, AspectRatio> ToAspectRatio = new(value => value);

    public static readonly EitherConverter EitherConverter = EitherConverter.Instance;

    public static readonly FuncValueConverter<ISettingsEntry, Control?> SettingsEntryConverter = new(value => value is null ? null : MaterialSettingsEntry.Create(value));

    public static readonly FuncValueConverter<string?, string?> OptionalText = new(value => string.IsNullOrWhiteSpace(value) ? null : value);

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

    public static readonly FuncValueConverter<object?, bool> IsIllustration = new(value => value is Illustration);

    public static readonly FuncValueConverter<object?, bool> IsInteractiveIllustration = new(value =>
        value is Illustration illustration && !BlockedContentHelper.IsBlockedPlaceholder(illustration));

    public static readonly FuncValueConverter<object?, long> IllustrationId = new(value =>
        value is Illustration illustration ? illustration.Id : 0);

    public static readonly FuncValueConverter<object?, bool> IsInteractiveWork = new(value =>
        value is not null && !BlockedContentHelper.IsBlockedPlaceholder(value));

    public static readonly FuncValueConverter<string?, string?> HtmlToPlainText = new(value =>
        value is null
            ? null
            : WebUtility.HtmlDecode(HtmlTagRegex.Replace(LineBreakRegex.Replace(value, "\n"), "")));

    public static readonly FuncValueConverter<Symbol, MaterialSymbol> LegacySymbolConverter =
        new(value => new MaterialSymbol { Symbol = MaterialIconMap.FromLegacy(value) });

    public static readonly FuncValueConverter<MaterialSymbolCodepoint, MaterialSymbol> MaterialIconConverter =
        new(value => new MaterialSymbol { Symbol = value });

    public static readonly FuncValueConverter<string, FontFamily?> FontFamilyConverter = new(static font => FontFamilyHelper.Create(font));

    public static readonly IMultiValueConverter LongEquals = new FuncMultiValueConverter<long, bool>(static values =>
    {
        var list = values as IReadOnlyList<long> ?? [.. values];
        return list.Count >= 2 && list[1] > 0 && list[0] == list[1];
    });

    public static readonly FuncValueConverter<WorkSubscriptionType, string> WorkSubscriptionTypeText =
        new(static value => SymbolComboBoxItem.GetResource(value));

    public static readonly FuncValueConverter<WorkSubscriptionWorkKind, string> WorkSubscriptionKindText =
        new(static value => SymbolComboBoxItem.GetResource(value));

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
