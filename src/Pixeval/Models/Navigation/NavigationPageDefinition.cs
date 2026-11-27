// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Diagnostics.CodeAnalysis;
using MaterialSymbols;

namespace Pixeval.Models.Navigation;

public sealed record NavigationPageDefinition(
    string Key,
    [property: DynamicallyAccessedMembers(DynamicallyAccessedMemberTypes.PublicParameterlessConstructor)]
    [param: DynamicallyAccessedMembers(DynamicallyAccessedMemberTypes.PublicParameterlessConstructor)]
    Type PageType,
    MaterialSymbolCodepoint Icon,
    string HeaderResource,
    string Header,
    bool NeedLogin);
