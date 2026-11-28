// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using Pixeval.Controls;

namespace Pixeval.Services.Core;

public interface IDialogService
{
    Task<bool> ConfirmAsync(string title, string message, CancellationToken token = default);

    Task ShowReadingSheetAsync(string title, Avalonia.Controls.Control content, CancellationToken token = default);
}
