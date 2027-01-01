using Microsoft.UI.Dispatching;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.Foundation;
using Windows.UI.ViewManagement;
using VirtualKeyModifiers = Windows.System.VirtualKeyModifiers;

namespace Screenshot.Studio.Editor;

/// <summary>What the mouse, a pen and fingers do with the image.</summary>
internal sealed partial class EditorCanvas
{
    /// <summary>How far one step of the wheel leads, in lengths of the window, as in the browsers.</summary>
    private const double Notch = 100;

    /// <summary>What Windows counts for that.</summary>
    private const int WheelStep = 120;

    /// <summary>A finger that has not moved further than that has not moved at all.</summary>
    private const double Shaky = 8;

    /// <summary>How fast the image moves for each length that the pointer is beyond the edge, in lengths for each second.</summary>
    private const double Haste = 8;

    /// <summary>While somebody zooms, the image stays as sharp as it is.</summary>
    private static readonly TimeSpan s_rest = TimeSpan.FromMilliseconds(200);

    private readonly ClickCounter _clicks = new(TimeSpan.FromMilliseconds(new UISettings().DoubleClickTime));
    private readonly Pinch _pinch = new();
    private readonly DispatcherQueueTimer _clock = DispatcherQueue.GetForCurrentThread().CreateTimer();

    private Gesture _gesture;

    /// <summary>The mouse, the pen or the finger that has begun it.</summary>
    private uint _pointer;

    /// <summary>Where it was then. The image may have been scrolled already.</summary>
    private (Point Place, TimeSpan Moment) _start;
    private (double X, double Y) _before;

    /// <summary>Where it is now. Null while it is somewhere else.</summary>
    private Point? _at;

    /// <summary>How far the image has moved because of it, more exactly than the engine counts.</summary>
    private (double X, double Y)? _drift;
    private InputSystemCursorShape? _cursor;
    private bool _isPointerOld;

    /// <summary>What goes on for as long as something is pressed.</summary>
    private enum Gesture
    {
        None,

        /// <summary>The engine follows the pointer.</summary>
        Drawing,

        /// <summary>The image follows it.</summary>
        Panning,

        /// <summary>One finger is down, and nobody knows yet whether there is going to be another one.</summary>
        Waiting,
        Pinching,
    }

    /// <summary>Something follows the pointer, and is not finished yet.</summary>
    public bool IsDrawing => _gesture == Gesture.Drawing;

    /// <summary>Somebody holds other keys down by now, and the same place may mean something else with them.</summary>
    public void Reconsider()
    {
        if (_model is { } model && _at is { } at) Drag(model, [(at.X, at.Y)]);
    }

    protected override void OnPointerPressed(PointerRoutedEventArgs args)
    {
        base.OnPointerPressed(args);
        // It may also be another finger, or the hand that holds the pen.
        if (_model is not { } model || _gesture is Gesture.Drawing or Gesture.Panning) return;
        var point = args.GetCurrentPoint(this);
        var isTouch = args.Pointer.PointerDeviceType == PointerDeviceType.Touch;
        if (isTouch) _pinch.Press(point.PointerId, point.Position.X, point.Position.Y);
        if (_gesture == Gesture.None)
        {
            (_pointer, _at) = (point.PointerId, point.Position);
            _start = (point.Position, TimeSpan.FromMicroseconds((long)point.Timestamp));
        }
        switch (_gesture)
        {
            case Gesture.None when point.Properties.IsMiddleButtonPressed:
                (_gesture, _before) = (Gesture.Panning, model.State.Offset);
                Wear(InputSystemCursorShape.SizeAll);
                break;
            case Gesture.None when isTouch:
                _gesture = Gesture.Waiting;
                break;
            case Gesture.None when point.Properties.IsLeftButtonPressed:
                Begin(model);
                break;
            case Gesture.Waiting when _pinch.IsActive:
                _gesture = Gesture.Pinching;
                break;
            default:
                return;
        }
        args.Handled = true;
        CapturePointer(args.Pointer);
    }

    protected override void OnPointerMoved(PointerRoutedEventArgs args)
    {
        base.OnPointerMoved(args);
        if (_model is not { } model || IsSomethingElse(args.Pointer)) return;
        var (x, y) = At(args.GetCurrentPoint(this));
        _at = new Point(x, y);
        switch (_gesture)
        {
            case Gesture.None:
                ShowPointer(model);
                break;
            case Gesture.Waiting when Math.Max(Math.Abs(x - _start.Place.X), Math.Abs(y - _start.Place.Y)) > Shaky:
                Begin(model);
                goto case Gesture.Drawing;
            case Gesture.Drawing:
                // Of a line that is drawn by hand every place counts. The newest one comes first.
                var way = MarkTools.IsFreehand(model.State.Tool) ? args.GetIntermediatePoints(this).Select(At).Reverse() : [(x, y)];
                Drag(model, way);
                break;
            case Gesture.Panning:
                Scroll((_before.X + _start.Place.X - x, _before.Y + _start.Place.Y - y));
                break;
            case Gesture.Pinching when _pinch.Move(args.Pointer.PointerId, x, y) is { } change:
                model.ZoomTo(model.State.Zoom * change.Factor, change.X - change.Dx, change.Y - change.Dy, isSettled: false);
                model.ScrollTo((model.State.Offset.X - change.Dx, model.State.Offset.Y - change.Dy));
                _clock.Start();
                break;
        }
        args.Handled = _gesture != Gesture.None;
    }

    protected override void OnPointerReleased(PointerRoutedEventArgs args)
    {
        base.OnPointerReleased(args);
        args.Handled = _gesture != Gesture.None;
        // A finger that was down only for a moment has pressed something.
        if (_gesture == Gesture.Waiting && _model is { } model) Begin(model);
        End(args.Pointer);
        ReleasePointerCapture(args.Pointer);
    }

    protected override void OnPointerCanceled(PointerRoutedEventArgs args)
    {
        base.OnPointerCanceled(args);
        End(args.Pointer);
    }

    protected override void OnPointerCaptureLost(PointerRoutedEventArgs args)
    {
        base.OnPointerCaptureLost(args);
        End(args.Pointer);
    }

    protected override void OnPointerExited(PointerRoutedEventArgs args)
    {
        base.OnPointerExited(args);
        if (_gesture == Gesture.None) _at = null;
    }

    protected override void OnPointerWheelChanged(PointerRoutedEventArgs args)
    {
        base.OnPointerWheelChanged(args);
        if (_model is not { } model) return;
        args.Handled = true;
        var point = args.GetCurrentPoint(this);
        var (delta, (x, y)) = (point.Properties.MouseWheelDelta, At(point));
        // Two fingers on a touchpad that come closer to each other arrive as this as well.
        if (args.KeyModifiers.HasFlag(VirtualKeyModifiers.Control))
        {
            _glide.Stop();
            model.ZoomTo(model.State.Zoom * EditorZoom.Factor(delta), x, y, isSettled: false);
            _clock.Start();
            return;
        }
        var distance = (double)delta / WheelStep * Notch;
        var (dx, dy) = point.Properties.IsHorizontalMouseWheel ? (distance, 0.0)
            : args.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift) ? (-distance, 0.0)
            : (0.0, -distance);
        var from = _glide.IsMoving ? _glide.Goal : model.State.Offset;
        var to = model.Within((from.X + dx, from.Y + dy));
        // A touchpad glides by itself.
        if (Motion.IsCalm || delta % WheelStep != 0) Scroll(to);
        else
        {
            _glide.Begin(model.State.Offset, to);
            Run();
        }
    }

    private static (double X, double Y) At(PointerPoint point) => (point.Position.X, point.Position.Y);

    private bool IsSomethingElse(Pointer pointer) =>
        _gesture is Gesture.Drawing or Gesture.Panning or Gesture.Waiting && pointer.PointerId != _pointer;

    private void ListenToRest()
    {
        (_clock.Interval, _clock.IsRepeating) = (s_rest, false);
        _clock.Tick += (_, _) => _model?.Settle();
    }

    private void Begin(EditorModel model)
    {
        _glide.Stop();
        LeaveText();
        var (place, moment) = _start;
        var follows = model.Press(place.X, place.Y, _clicks.Press(place.X, place.Y, moment));
        _gesture = follows ? Gesture.Drawing : Gesture.None;
        // A second click on a text opens it, and then its field has the keyboard.
        if (!model.IsTyping) Focus(FocusState.Pointer);
    }

    private void Drag(EditorModel model, IEnumerable<(double X, double Y)> way)
    {
        // A press does not always lead to something that follows the pointer.
        if (!IsDrawing) return;
        var held = Input.Held();
        model.Drag(way, keepsShape: held.HasFlag(Modifiers.Shift), isCentered: held.HasFlag(Modifiers.Alt));
    }

    private void End(Pointer pointer)
    {
        _pinch.Release(pointer.PointerId);
        // The finger that is left must not draw anything.
        if (_model is not { } model || IsSomethingElse(pointer) || (_gesture == Gesture.Pinching && !_pinch.IsEmpty)) return;
        var hasDrawn = IsDrawing;
        (_gesture, _drift) = (Gesture.None, null);
        if (hasDrawn) model.Ask(EditorRequest.Release);
        _isPointerOld = true;
        Run();
    }

    private void Scroll((double X, double Y) offset)
    {
        _glide.Stop();
        _model?.ScrollTo(offset);
    }

    /// <summary>Whoever draws or selects beyond the edge wants to get there.</summary>
    /// <returns>Whether the image has moved, and is going to move on.</returns>
    private bool Stray(TimeSpan elapsed)
    {
        if (!(IsDrawing || _text.IsDragging) || _model is not { } model || _at is not { } at) return false;
        var far = Haste * elapsed.TotalSeconds;
        var offset = model.State.Offset;
        // Somebody may have begun anew somewhere else since the last time.
        var goesOn = _drift is { } last && Math.Abs(last.X - offset.X) < 1 && Math.Abs(last.Y - offset.Y) < 1;
        var before = goesOn ? _drift!.Value : offset;
        var now = model.Within((before.X + Beyond(at.X, model.Room.Width) * far, before.Y + Beyond(at.Y, model.Room.Height) * far));
        if (now == before)
        {
            _drift = null;
            return false;
        }
        _drift = now;
        model.ScrollTo(now);
        // The pointer stays where it is, and the image moves below it.
        if (_text.IsDragging) _text.DragTo(at);
        else Drag(model, [(at.X, at.Y)]);
        return true;

        static double Beyond(double place, double room) => place < 0 ? place : Math.Max(place - room, 0);
    }

    // What the pointer looks like

    private void RenewPointer()
    {
        if (!_isPointerOld) return;
        _isPointerOld = false;
        if (_model is { } model && _gesture is Gesture.None or Gesture.Drawing) ShowPointer(model);
    }

    private void ShowPointer(EditorModel model)
    {
        if (_at is not { } at) return;
        Wear(model.PointerAt(at.X, at.Y) switch
        {
            "move" => InputSystemCursorShape.SizeAll,
            "resize-down" => InputSystemCursorShape.SizeNorthSouth,
            "resize-across" => InputSystemCursorShape.SizeWestEast,
            "resize-falling" => InputSystemCursorShape.SizeNorthwestSoutheast,
            "resize-rising" => InputSystemCursorShape.SizeNortheastSouthwest,
            "cross" => InputSystemCursorShape.Cross,
            "text" => InputSystemCursorShape.IBeam,
            _ => InputSystemCursorShape.Arrow,
        });
    }

    private void Wear(InputSystemCursorShape shape)
    {
        if (_cursor == shape) return;
        _cursor = shape;
        ProtectedCursor = InputSystemCursor.Create(shape);
    }
}
