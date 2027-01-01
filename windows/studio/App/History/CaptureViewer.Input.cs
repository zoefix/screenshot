using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.Foundation;
using Windows.System;

namespace Screenshot.Studio.History;

/// <summary>What the mouse and the keys do with a large capture.</summary>
internal sealed partial class CaptureViewer
{
    /// <summary>Of the larger and the smaller step of a zoom.</summary>
    private const double Step = 1.25;

    // The keys beside the letters, which Windows has no names for.
    private const VirtualKey Plus = (VirtualKey)0xBB;
    private const VirtualKey Minus = (VirtualKey)0xBD;

    private bool HasKeyboard => _scroller.FocusState != FocusState.Unfocused;

    private void ListenToEverything()
    {
        var clock = DispatcherQueue.CreateTimer();
        (clock.Interval, clock.IsRepeating) = (s_rest, false);
        clock.Tick += async (_, _) => await Sharpen(isNew: false, _loading.Token);
        _scroller.ViewChanged += (_, _) =>
        {
            ShowZoom();
            clock.Start();
        };
        _stage.SizeChanged += (_, _) =>
        {
            Arrange();
            clock.Start();
        };
        PreviewKeyDown += OnKeyDown;
        _scroller.DoubleTapped += (_, args) =>
        {
            args.Handled = true;
            Left?.Invoke();
        };
        _scroller.ContextRequested += OnContextRequested;
        _frame.CanDrag = true;
        _frame.DragStarting += (_, args) => DragBegun?.Invoke(args);
        _frame.DropCompleted += (_, args) => DragEnded?.Invoke(args.DropResult);
        _zoom.Changed += change => ZoomTo(change switch
        {
            ZoomChange.In => _scroller.ZoomFactor * Step,
            ZoomChange.Out => _scroller.ZoomFactor / Step,
            // Once more leads back.
            _ => _scroller.ZoomFactor > 1.001 ? 1 : 1 / _fitting,
        });
    }

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        if (!args.TryGetPosition(_stage, out var at)) at = new Point(_stage.ActualWidth / 2, _stage.ActualHeight / 2);
        args.Handled = true;
        MenuWanted?.Invoke(_stage, at);
    }

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        var held = Input.Held();
        var isFirst = !args.KeyStatus.WasKeyDown;
        switch (held, args.Key)
        {
            case (Modifiers.Control, Plus or VirtualKey.Add):
                ZoomTo(_scroller.ZoomFactor * Step);
                break;
            case (Modifiers.Control, Minus or VirtualKey.Subtract):
                ZoomTo(_scroller.ZoomFactor / Step);
                break;
            // The same as in the app for macOS: 0 is the size on the screen, and 9 everything at once.
            case (Modifiers.Control, VirtualKey.Number0 or VirtualKey.NumberPad0):
                ZoomTo(1 / _fitting);
                break;
            case (Modifiers.Control, VirtualKey.Number9 or VirtualKey.NumberPad9):
                ZoomTo(1);
                break;
            case (Modifiers.None, VirtualKey.Escape or VirtualKey.Back):
                if (isFirst) Left?.Invoke();
                break;
            // A button needs these keys itself.
            case (Modifiers.None, VirtualKey.Space) when HasKeyboard:
                if (isFirst) Left?.Invoke();
                break;
            case (Modifiers.None, VirtualKey.Left) when HasKeyboard:
                Stepped?.Invoke(-1);
                break;
            case (Modifiers.None, VirtualKey.Right) when HasKeyboard:
                Stepped?.Invoke(1);
                break;
            case (Modifiers.None, VirtualKey.Up or VirtualKey.Down) when HasKeyboard:
                var distance = args.Key == VirtualKey.Down ? 0.15 : -0.15;
                if (!Scroll(distance)) Stepped?.Invoke(Math.Sign(distance));
                break;
            case (Modifiers.None, VirtualKey.PageUp) when HasKeyboard:
                Scroll(-0.9);
                break;
            case (Modifiers.None, VirtualKey.PageDown) when HasKeyboard:
                Scroll(0.9);
                break;
            case (Modifiers.None, VirtualKey.Home) when HasKeyboard:
                Scroll(double.NegativeInfinity);
                break;
            case (Modifiers.None, VirtualKey.End) when HasKeyboard:
                Scroll(double.PositiveInfinity);
                break;
            default:
                if (HistoryKeys.ActionOf(args.Key, held) is not { } action || (action == HistoryAction.Edit && !HasKeyboard)) return;
                // Space has closed it already.
                if (action == HistoryAction.Preview) return;
                if (isFirst) Wanted?.Invoke(action);
                break;
        }
        args.Handled = true;
    }

    /// <summary>Goes up or down, or sideways if there is nothing more above or below.</summary>
    /// <param name="share">Of what can be seen.</param>
    /// <returns>False when all of the capture can be seen.</returns>
    private bool Scroll(double share)
    {
        if (_scroller.ScrollableHeight > 1)
        {
            var offset = Math.Clamp(_scroller.VerticalOffset + share * _scroller.ViewportHeight, 0, _scroller.ScrollableHeight);
            _scroller.ChangeView(null, offset, null, Motion.IsCalm);
            return true;
        }
        if (_scroller.ScrollableWidth <= 1) return false;
        var aside = Math.Clamp(_scroller.HorizontalOffset + share * _scroller.ViewportWidth, 0, _scroller.ScrollableWidth);
        _scroller.ChangeView(aside, null, null, Motion.IsCalm);
        return true;
    }
}
