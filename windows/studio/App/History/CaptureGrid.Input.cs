using Microsoft.UI.Dispatching;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using Windows.System;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Screenshot.Studio.History;

/// <summary>What the mouse, a finger and the keys do with the captures. The rules for the selection are in the core.</summary>
internal sealed partial class CaptureGrid
{
    private static readonly TimeSpan s_frame = TimeSpan.FromMilliseconds(16);

    /// <summary>Scrolls while somebody draws a frame beyond the edge.</summary>
    private DispatcherQueueTimer? _roller;

    /// <summary>The capture on which the button went down, if it still matters when it goes up.</summary>
    private int? _pressed;

    /// <summary>Where somebody has begun to draw a frame, and where the pointer is now.</summary>
    private ((double X, double Y) From, (double X, double Y) To, bool Adds)? _drawn;
    private CaptureCell? _hovered;

    /// <summary>Captures leave for another program. Gets what to fill in, and the one under the pointer.</summary>
    public event Action<DragStartingEventArgs, CaptureCell>? DragBegun;

    /// <summary>Somebody has taken them, or nobody has.</summary>
    public event Action<DataPackageOperation>? DragEnded;

    // The mouse

    private void ListenToPointer()
    {
        _panel.PointerPressed += OnPressed;
        _panel.PointerMoved += OnMoved;
        _panel.PointerReleased += OnReleased;
        _panel.PointerExited += (_, _) => Hover(null);
        _panel.PointerCaptureLost += (_, _) => EndFrame();
        _panel.Tapped += OnTapped;
        _panel.DoubleTapped += (_, args) =>
        {
            var at = args.GetPosition(_panel);
            if (_panel.Layout.PlaceAt(at.X, at.Y) is null) return;
            args.Handled = true;
            Wanted?.Invoke(HistoryAction.Preview);
        };
        _panel.ContextRequested += OnContextRequested;
    }

    private void OnPressed(object sender, PointerRoutedEventArgs args)
    {
        var point = args.GetCurrentPoint(_panel);
        if (IsFinger(point.PointerDeviceType)) return;
        var (x, y) = (point.Position.X, point.Position.Y);
        var place = _panel.Layout.PlaceAt(x, y);
        var isControl = args.KeyModifiers.HasFlag(VirtualKeyModifiers.Control);
        var isShift = args.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift);
        switch (point.Properties.PointerUpdateKind)
        {
            case PointerUpdateKind.LeftButtonPressed when place is { } pressed:
                _pressed = _model.Selection.Press(pressed, isControl, isShift) ? pressed : null;
                GiveKeyboard(pressed, FocusState.Pointer);
                args.Handled = true;
                break;
            case PointerUpdateKind.LeftButtonPressed:
                if (!isControl) _model.Selection.None();
                TakeKeyboard(FocusState.Pointer);
                if (_panel.CapturePointer(args.Pointer)) _drawn = ((x, y), (x, y), isControl);
                args.Handled = true;
                break;
            case PointerUpdateKind.RightButtonPressed when place is { } pointed:
                _model.Selection.Point(pointed);
                GiveKeyboard(pointed, FocusState.Pointer);
                args.Handled = true;
                break;
        }
    }

    private void OnMoved(object sender, PointerRoutedEventArgs args)
    {
        var at = args.GetCurrentPoint(_panel).Position;
        if (_drawn is { } drawn)
        {
            _drawn = drawn with { To = (at.X, at.Y) };
            DrawFrame();
        }
        else
        {
            Hover(_panel.Layout.PlaceAt(at.X, at.Y) is { } place ? _panel.CellAt(place) : null);
        }
    }

    private void OnReleased(object sender, PointerRoutedEventArgs args)
    {
        if (_drawn is not null)
        {
            _panel.ReleasePointerCapture(args.Pointer);
            EndFrame();
            return;
        }
        var at = args.GetCurrentPoint(_panel).Position;
        if (_pressed is { } pressed && _panel.Layout.PlaceAt(at.X, at.Y) == pressed) _model.Selection.Release(pressed);
        _pressed = null;
    }

    private void OnTapped(object sender, TappedRoutedEventArgs args)
    {
        if (!IsFinger(args.PointerDeviceType)) return;
        var at = args.GetPosition(_panel);
        if (_panel.Layout.PlaceAt(at.X, at.Y) is { } place)
        {
            _model.Selection.Walk(place, onlyMoves: false, extends: false);
            GiveKeyboard(place, FocusState.Pointer);
        }
        else
        {
            _model.Selection.None();
        }
        args.Handled = true;
    }

    /// <summary>It may be about to scroll, so nothing happens before it goes up again.</summary>
    private static bool IsFinger(PointerDeviceType kind) => kind is PointerDeviceType.Touch or PointerDeviceType.Pen;

    private void Hover(CaptureCell? cell)
    {
        if (_hovered == cell) return;
        if (_hovered is not null) _hovered.IsHovered = false;
        _hovered = cell;
        if (cell is not null) cell.IsHovered = true;
    }

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        // From the keyboard it is about what is selected, wherever the pointer is.
        if (args.TryGetPosition(_panel, out var at))
        {
            if (_panel.Layout.PlaceAt(at.X, at.Y) is not { } place) return;
            _model.Selection.Point(place);
        }
        else
        {
            if (_model.Selection.Current is not { } place) return;
            _model.Selection.Point(place);
            Reveal(place);
            var box = _panel.Layout.Cell(place);
            at = new Point(box.Left + box.Width / 2, box.Top + box.Height / 2);
        }
        args.Handled = true;
        MenuWanted?.Invoke(_panel, at);
    }

    private void OnDragStarting(CaptureCell cell, DragStartingEventArgs args)
    {
        // The button goes up somewhere else.
        _pressed = null;
        Hover(null);
        if (!cell.IsSelected) _model.Selection.Point(cell.Place);
        DragBegun?.Invoke(args, cell);
    }

    // A frame around several captures

    private void DrawFrame()
    {
        if (_drawn is not { } drawn) return;
        var box = Box.Between(drawn.From, drawn.To);
        _panel.Band = box;
        _model.Selection.Frame(_panel.Layout.Within(box), drawn.Adds);
        var beyond = Beyond(drawn.To.Y);
        if (beyond == 0)
        {
            _roller?.Stop();
            return;
        }
        if (_roller is null)
        {
            _roller = DispatcherQueue.CreateTimer();
            _roller.Interval = s_frame;
            _roller.Tick += (_, _) => Roll();
        }
        if (!_roller.IsRunning) _roller.Start();
    }

    /// <summary>How far a position is above or below what can be seen.</summary>
    private double Beyond(double y)
    {
        var (top, bottom) = (_scroller.VerticalOffset, _scroller.VerticalOffset + _scroller.ViewportHeight);
        return y < top ? y - top : y > bottom ? y - bottom : 0;
    }

    /// <summary>The further the pointer is outside, the faster.</summary>
    private void Roll()
    {
        var step = Math.Clamp((_drawn is { } now ? Beyond(now.To.Y) : 0) * 0.2, -40, 40);
        if (_drawn is not { } drawn || step == 0)
        {
            _roller?.Stop();
            return;
        }
        var offset = Math.Clamp(_scroller.VerticalOffset + step, 0, _scroller.ScrollableHeight);
        // The pointer stays where it is on the screen, and the captures move below it.
        _drawn = drawn with { To = (drawn.To.X, drawn.To.Y + offset - _scroller.VerticalOffset) };
        Scroll(offset);
        DrawFrame();
    }

    private void EndFrame()
    {
        if (_drawn is null) return;
        _drawn = null;
        _roller?.Stop();
        _panel.Band = null;
        _model.Selection.EndFrame();
    }

    // The keyboard

    private void OnGettingFocus(UIElement sender, GettingFocusEventArgs args)
    {
        if (args.InputDevice != FocusInputDeviceKind.Keyboard || HasKeyboard || _model.Shown.Count == 0) return;
        // The Tab key stops once for all of them, at the one that had the keyboard last.
        var place = _model.Selection.Current ?? FirstInSight();
        _model.Selection.Walk(place, onlyMoves: true, extends: false);
        if (_panel.CellAt(place) is { } cell && args.TrySetNewFocusedElement(cell)) args.Handled = true;
    }

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        var held = Input.Held();
        if ((held & (Modifiers.Alt | Modifiers.Windows)) != 0) return;
        var (isControl, isShift) = (held.HasFlag(Modifiers.Control), held.HasFlag(Modifiers.Shift));
        if (DirectionOf(args.Key) is { } direction)
        {
            Walk(direction, isControl, isShift);
            args.Handled = true;
            return;
        }
        var selection = _model.Selection;
        switch (args.Key)
        {
            case VirtualKey.Space when isControl:
                selection.Toggle();
                break;
            case VirtualKey.A when isControl:
                selection.All();
                break;
            case VirtualKey.Escape when selection.Count > 0:
                selection.None();
                break;
            default:
                if (HistoryKeys.ActionOf(args.Key, held) is not { } action) return;
                // A key that is held down must not do it again and again.
                if (!args.KeyStatus.WasKeyDown) Act(action);
                break;
        }
        args.Handled = true;
    }

    /// <summary>It is about the one with the keyboard when nothing is selected.</summary>
    private void Act(HistoryAction action)
    {
        if (_model.Selection is { Count: 0, Current: { } place } selection) selection.Point(place);
        Wanted?.Invoke(action);
    }

    private void Walk(Direction direction, bool isControl, bool isShift)
    {
        if (_model.Shown.Count == 0) return;
        var selection = _model.Selection;
        var place = selection.Current is { } current && (selection.Count > 0 || isControl)
            ? _panel.Layout.Step(current, direction, _scroller.ViewportHeight)
            : selection.Current ?? FirstInSight();
        selection.Walk(place, isControl, isShift);
        Reveal(place);
        GiveKeyboard(place, FocusState.Keyboard);
    }

    private static Direction? DirectionOf(VirtualKey key) => key switch
    {
        VirtualKey.Left => Direction.Left,
        VirtualKey.Right => Direction.Right,
        VirtualKey.Up => Direction.Up,
        VirtualKey.Down => Direction.Down,
        VirtualKey.PageUp => Direction.PageUp,
        VirtualKey.PageDown => Direction.PageDown,
        VirtualKey.Home => Direction.First,
        VirtualKey.End => Direction.Last,
        _ => null,
    };
}
