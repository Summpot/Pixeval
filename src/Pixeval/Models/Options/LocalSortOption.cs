// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Models.Options;

[LocalizationMetadata]
public enum LocalSortOption
{
    [LocalizedResource(MaterialSymbolCodepoint.Sort, EnumResources.LocalSortOption.DoNotSort)]
    DoNotSort,

    [LocalizedResource(MaterialSymbolCodepoint.TrendingUp, EnumResources.LocalSortOption.PopularityDescending)]
    PopularityDescending,

    [LocalizedResource(MaterialSymbolCodepoint.ArrowDownward, EnumResources.LocalSortOption.PublishDateDescending)]
    PublishDateDescending,

    [LocalizedResource(MaterialSymbolCodepoint.ArrowUpward, EnumResources.LocalSortOption.PublishDateAscending)]
    PublishDateAscending
}
