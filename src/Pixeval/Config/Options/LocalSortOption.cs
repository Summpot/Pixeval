// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Config;

public enum LocalSortOption
{
    [LocalizedResource(MaterialSymbolCodepoint.Sort, nameof(Strings.EnumLocalSortOptionDoNotSort))]
    DoNotSort,

    [LocalizedResource(MaterialSymbolCodepoint.TrendingUp, nameof(Strings.EnumLocalSortOptionPopularityDescending))]
    PopularityDescending,

    [LocalizedResource(MaterialSymbolCodepoint.ArrowDownward, nameof(Strings.EnumLocalSortOptionPublishDateDescending))]
    PublishDateDescending,

    [LocalizedResource(MaterialSymbolCodepoint.ArrowUpward, nameof(Strings.EnumLocalSortOptionPublishDateAscending))]
    PublishDateAscending
}
