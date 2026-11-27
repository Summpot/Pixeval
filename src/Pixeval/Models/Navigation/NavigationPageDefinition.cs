// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using Avalonia.Controls;
using MaterialSymbols;

namespace Pixeval.Models.Navigation;

public sealed record NavigationPageDefinition(
    string Key,
    Type PageType,
    Func<Page> CreatePage,
    MaterialSymbolCodepoint Icon,
    string HeaderResource,
    string Header,
    bool NeedLogin);
