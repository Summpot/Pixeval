// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Config;

public enum IllustrationViewerAutoPlayMode
{
    [LocalizedResource(MaterialSymbolCodepoint.ArrowRightAlt, nameof(Strings.EnumIllustrationViewerAutoPlayModeSequential))]
    Sequential,

    [LocalizedResource(MaterialSymbolCodepoint.Replay, nameof(Strings.EnumIllustrationViewerAutoPlayModeLoop))]
    Loop
}
