// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using MaterialSymbols;
using Pixeval.Attributes;

namespace Pixeval.Models.Options;

[LocalizationMetadata]
public enum IllustrationViewerAutoPlayScope
{
    [LocalizedResource(MaterialSymbolCodepoint.Image, EnumResources.IllustrationViewerAutoPlayScope.CurrentWork)]
    CurrentWork,

    [LocalizedResource(MaterialSymbolCodepoint.Collections, EnumResources.IllustrationViewerAutoPlayScope.AllWorks)]
    AllWorks
}
