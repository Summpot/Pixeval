// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Linq;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.VisualTree;
using Pixeval.Config;

namespace Pixeval.Views.Home;

public sealed partial class HomePageCardControl
{
    private const string PressedClass = "pressed";

    private Border? _pressedResizeHandle;

    private void Card_OnPointerPressed(object? sender, PointerPressedEventArgs e)
    {
        if (!IsEditing || _pointerEditState is not null || Parent is not Grid layoutGrid
            || IsQuickDeleteEvent(e)
            || !e.GetCurrentPoint(this).Properties.IsLeftButtonPressed)
        {
            return;
        }

        var handle = e.Source as Border;
        var action = handle?.Parent == ResizeHandlesLayer && handle.Tag is HomeCardEditAction resize
            ? resize
            : HomeCardEditAction.Move;
        _pointerEditState = new(action, e.Pointer, layoutGrid, e.GetPosition(layoutGrid), HomeCardBounds.From(Card));
        SetPressedResizeHandle(action is HomeCardEditAction.Move ? null : handle);
        e.Pointer.Capture(RootPanel);
        CardSelected?.Invoke(this, new(Card));
        e.Handled = true;
    }

    private bool IsQuickDeleteEvent(PointerPressedEventArgs e) =>
        e.Source is Visual visual
        && visual.GetSelfAndVisualAncestors().Contains(QuickDeleteButton);

    private void Card_OnPointerMoved(object? sender, PointerEventArgs e)
    {
        if (_pointerEditState is not { } state || state.Pointer != e.Pointer
            || !e.GetCurrentPoint(this).Properties.IsLeftButtonPressed)
            return;

        var candidate = CreateCandidate(e, state);
        if (candidate != state.Preview && AcceptsBounds(candidate))
        {
            state.Preview = candidate;
            ApplyVisualBounds(candidate);
        }

        e.Handled = true;
    }

    private void Card_OnPointerReleased(object? sender, PointerReleasedEventArgs e)
    {
        if (_pointerEditState?.Pointer != e.Pointer || e.InitialPressMouseButton is not MouseButton.Left)
            return;

        CompleteEdit();
        e.Handled = true;
    }

    private void Card_OnPointerCaptureLost(object? sender, PointerCaptureLostEventArgs e)
    {
        if (_pointerEditState?.Pointer == e.Pointer && e.Pointer.Captured != RootPanel)
            CompleteEdit();
    }

    private bool AcceptsBounds(HomeCardBounds candidate)
    {
        var args = new HomeCardEditPreviewEventArgs(Card, candidate);
        EditPreview?.Invoke(this, args);
        return args.Accepted;
    }

    private HomeCardBounds CreateCandidate(PointerEventArgs e, PointerEditState state)
    {
        var pointerPosition = e.GetPosition(state.LayoutGrid);
        var deltaColumn = GetGridDelta(pointerPosition.X - state.StartPoint.X, state.LayoutGrid.Bounds.Width, state.LayoutGrid.ColumnSpacing, ColumnCount);
        var deltaRow = GetGridDelta(pointerPosition.Y - state.StartPoint.Y, state.LayoutGrid.Bounds.Height, state.LayoutGrid.RowSpacing, RowCount);
        var (left, top, width, height) = state.StartBounds;
        var right = left + width;
        var bottom = top + height;

        switch (state.Action)
        {
            case HomeCardEditAction.Move:
                left += deltaColumn;
                top += deltaRow;
                right = left + width;
                bottom = top + height;
                break;
            case HomeCardEditAction.ResizeLeft:
                left += deltaColumn;
                break;
            case HomeCardEditAction.ResizeTop:
                top += deltaRow;
                break;
            case HomeCardEditAction.ResizeRight:
                right += deltaColumn;
                break;
            case HomeCardEditAction.ResizeBottom:
                bottom += deltaRow;
                break;
            case HomeCardEditAction.ResizeTopLeft:
                left += deltaColumn;
                top += deltaRow;
                break;
            case HomeCardEditAction.ResizeTopRight:
                right += deltaColumn;
                top += deltaRow;
                break;
            case HomeCardEditAction.ResizeBottomRight:
                right += deltaColumn;
                bottom += deltaRow;
                break;
            case HomeCardEditAction.ResizeBottomLeft:
                left += deltaColumn;
                bottom += deltaRow;
                break;
            default:
                throw new ArgumentOutOfRangeException(nameof(state), state.Action, null);
        }

        EnsureMinimumSize(state.Action, ref left, ref top, ref right, ref bottom);
        ClampToGrid(state.Action, ref left, ref top, ref right, ref bottom);
        return new(left, top, right - left, bottom - top);
    }

    private const int MinimumSpan = 1;

    private static void EnsureMinimumSize(HomeCardEditAction action, ref int left, ref int top, ref int right, ref int bottom)
    {
        if (right - left < MinimumSpan)
        {
            if (action is HomeCardEditAction.ResizeLeft or HomeCardEditAction.ResizeTopLeft or HomeCardEditAction.ResizeBottomLeft)
                left = right - MinimumSpan;
            else
                right = left + MinimumSpan;
        }

        if (bottom - top >= MinimumSpan)
            return;

        if (action is HomeCardEditAction.ResizeTop or HomeCardEditAction.ResizeTopLeft or HomeCardEditAction.ResizeTopRight)
            top = bottom - MinimumSpan;
        else
            bottom = top + MinimumSpan;
    }

    private void ClampToGrid(HomeCardEditAction action, ref int left, ref int top, ref int right, ref int bottom)
    {
        if (action is HomeCardEditAction.Move)
        {
            var width = right - left;
            var height = bottom - top;
            left = int.Clamp(left, 0, ColumnCount - width);
            top = int.Clamp(top, 0, RowCount - height);
            right = left + width;
            bottom = top + height;
            return;
        }

        left = int.Clamp(left, 0, ColumnCount - MinimumSpan);
        top = int.Clamp(top, 0, RowCount - MinimumSpan);
        right = int.Clamp(right, left + MinimumSpan, ColumnCount);
        bottom = int.Clamp(bottom, top + MinimumSpan, RowCount);
    }

    private void ApplyVisualBounds(HomeCardBounds bounds)
    {
        Grid.SetColumn(this, bounds.Column);
        Grid.SetRow(this, bounds.Row);
        Grid.SetColumnSpan(this, bounds.ColumnSpan);
        Grid.SetRowSpan(this, bounds.RowSpan);
    }

    private void CompleteEdit(bool commit = true)
    {
        if (_pointerEditState is not { } state)
            return;

        _pointerEditState = null;
        SetPressedResizeHandle(null);
        if (state.Pointer.Captured == RootPanel)
            state.Pointer.Capture(null);

        // Another editor can move this card or occupy its destination while the pointer is held.
        var current = HomeCardBounds.From(Card);
        var originalCard = Card;
        var changed = commit && current == state.StartBounds && state.Preview != current && AcceptsBounds(state.Preview);
        if (changed)
            Card = state.Preview.ApplyTo(Card);
        else
            ApplyVisualBounds(current);
        if (!_isDisposed)
            EditCompleted?.Invoke(this, new(Card, originalCard, changed));
    }

    private void SetPressedResizeHandle(Border? handle)
    {
        if (_pressedResizeHandle == handle)
            return;

        _pressedResizeHandle?.Classes.Remove(PressedClass);
        _pressedResizeHandle = handle;
        _pressedResizeHandle?.Classes.Add(PressedClass);
    }

    private static int GetGridDelta(double delta, double extent, double spacing, int count)
    {
        if (extent <= 0 || count <= 0)
            return 0;

        var cellExtent = double.Max(1, (extent - spacing * (count - 1)) / count);
        return (int) double.Round(delta / (cellExtent + spacing), MidpointRounding.AwayFromZero);
    }

    private sealed class PointerEditState(
        HomeCardEditAction action,
        IPointer pointer,
        Grid layoutGrid,
        Point startPoint,
        HomeCardBounds startBounds)
    {
        public HomeCardEditAction Action { get; } = action;

        public IPointer Pointer { get; } = pointer;

        public Grid LayoutGrid { get; } = layoutGrid;

        public Point StartPoint { get; } = startPoint;

        public HomeCardBounds StartBounds { get; } = startBounds;

        public HomeCardBounds Preview { get; set; } = startBounds;
    }
}
