// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Config;

public enum IllustrationViewerAutoPlayScope
{
    [LocalizedResource(MaterialSymbolCodepoint.Image, nameof(Strings.EnumIllustrationViewerAutoPlayScopeCurrentWork))]
    CurrentWork,

    [LocalizedResource(MaterialSymbolCodepoint.Collections, nameof(Strings.EnumIllustrationViewerAutoPlayScopeAllWorks))]
    AllWorks
}
