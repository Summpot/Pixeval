// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System.Collections.Generic;
using Material3Expressive.Tokens;
using Pixeval.Utilities;
using AvaloniaEdit.Document;
using AvaloniaEdit.Rendering;
using Pixeval.Download;

namespace Pixeval.Views.Settings;

public sealed class MacroEditorColorizer : DocumentColorizingTransformer
{
    private static readonly Material3Expressive.Foundation.Tokens.MaterialTokenKey[] NestingColors =
        [MaterialTokens.Sys.Color.Primary, MaterialTokens.Sys.Color.Tertiary, MaterialTokens.Sys.Color.Secondary, MaterialTokens.Sys.Color.OnSurface];

    private IReadOnlyList<MacroHighlightSpan> _highlights = [];
    private IReadOnlyList<MacroDiagnostic> _diagnostics = [];
    private int _documentLength;

    public void Update(MacroAnalysisResult analysis, int documentLength)
    {
        _highlights = analysis.Highlights;
        _diagnostics = analysis.Diagnostics;
        _documentLength = documentLength;
    }

    protected override void ColorizeLine(DocumentLine line)
    {
        foreach (var highlight in _highlights)
        {
            if (!TryIntersect(highlight.Span, line, out var start, out var end))
                continue;

            var brush = MaterialBrush.Resolve(CurrentContext.TextView, NestingColors[highlight.NestingDepth % NestingColors.Length]);
            ChangeLinePart(start, end, element => element.TextRunProperties.SetForegroundBrush(brush));
        }

        foreach (var diagnostic in _diagnostics)
        {
            var span = Clamp(diagnostic.Span, _documentLength);
            if (!TryIntersect(span, line, out var start, out var end))
                continue;

            ChangeLinePart(start, end, element =>
            {
                element.TextRunProperties.SetBackgroundBrush(MaterialBrush.Resolve(CurrentContext.TextView, MaterialTokens.Sys.Color.ErrorContainer));
                element.TextRunProperties.SetForegroundBrush(MaterialBrush.Resolve(CurrentContext.TextView, MaterialTokens.Sys.Color.OnErrorContainer));
            });
        }
    }

    private static MacroTextSpan Clamp(MacroTextSpan span, int documentLength)
    {
        if (documentLength <= 0)
            return new MacroTextSpan(0, 0);

        var safeStart = int.Clamp(span.Start, 0, documentLength - 1);
        var spanEnd = span.Start + span.Length;
        var safeEnd = int.Clamp(int.Max(spanEnd, safeStart + 1), safeStart + 1, documentLength);
        return new MacroTextSpan(safeStart, safeEnd - safeStart);
    }

    private static bool TryIntersect(MacroTextSpan span, DocumentLine line, out int start, out int end)
    {
        start = int.Max(span.Start, line.Offset);
        end = int.Min(span.Start + span.Length, line.EndOffset);
        return start < end;
    }
}
