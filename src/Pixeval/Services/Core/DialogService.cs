// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using Pixeval.Controls;

namespace Pixeval.Services.Core;

public sealed class DialogService : IDialogService
{
    private readonly IUiHost _host;

    public DialogService(IUiHost host) => _host = host;

    public Task<bool> ConfirmAsync(string title, string message, CancellationToken token = default) =>
        _host.Container?.ConfirmAsync(title, message, token) ?? Task.FromResult(false);

    public Task<bool> ShowReadingSheetAsync(string title, Avalonia.Controls.Control content, CancellationToken token = default, string? secondaryAction = null) =>
        _host.Container?.ShowReadingSheetAsync(title, content, token, secondaryAction: secondaryAction) ?? Task.FromResult(false);
}

public sealed class NullDialogService : IDialogService
{
    public static NullDialogService Instance { get; } = new();

    public Task<bool> ConfirmAsync(string title, string message, CancellationToken token = default) => Task.FromResult(false);

    public Task<bool> ShowReadingSheetAsync(string title, Avalonia.Controls.Control content, CancellationToken token = default, string? secondaryAction = null) => Task.FromResult(false);
}
