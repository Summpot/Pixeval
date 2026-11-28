// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Models.Options;

[LocalizationMetadata]
public enum IllustrationViewerAutoPlayMode
{
    [LocalizedResource(MaterialSymbolCodepoint.ArrowRightAlt, EnumResources.IllustrationViewerAutoPlayMode.Sequential)]
    Sequential,

    [LocalizedResource(MaterialSymbolCodepoint.Repeat, EnumResources.IllustrationViewerAutoPlayMode.Loop)]
    Loop
}
