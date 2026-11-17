// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Threading;
using System.Threading.Tasks;
using Pixeval.Controls;

namespace Pixeval.Services.Core;

public interface IDialogService
{
    Task<ContentDialogResult> ShowContentDialogAsync(ContentDialog dialog, CancellationToken token = default);

    Task<ContentDialogResult> CreateOkCancelAsync(string title, object? content, CancellationToken token = default);

    Task<ContentDialogResult> CreateAcknowledgementAsync(string title, object? content, CancellationToken token = default);

    Task<ContentDialogResult> CreateAcknowledgementTaskAsync(string title, Func<ContentDialog, Task> updateAsync, CancellationToken token = default);
}
