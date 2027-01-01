using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Keyboard;
using Windows.Foundation;
using Windows.System;
using Windows.UI.ViewManagement;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Reading;

/// <summary>What the pointer and the keys do with the text in a picture.</summary>
internal sealed partial class PictureTextLayer
{
    private const Modifiers ControlShift = Modifiers.Control | Modifiers.Shift;

    /// <summary>Nobody holds a mouse still while they click. In points.</summary>
    private const double Still = 4;

    private static readonly UISettings s_system = new();
    private static readonly InputCursor s_letters = InputSystemCursor.Create(InputSystemCursorShape.IBeam);
    private static readonly InputCursor s_hand = InputSystemCursor.Create(InputSystemCursorShape.Hand);

    /// <summary>Somebody wants to have this on the clipboard.</summary>
    public event Action<string>? Copied;

    /// <summary>Somebody does something with the text, so they want to see all of the picture.</summary>
    public event Action? Touched;

    /// <summary>The pointer moves while it selects, wherever it is.</summary>
    public event Action<PointerRoutedEventArgs>? Pulled;

    /// <summary>The button went down on the text, and did not go up since then.</summary>
    public bool IsDragging { get; private set; }

    /// <summary>Goes on selecting to a point of this element.</summary>
    public void DragTo(Point at)
    {
        if (!IsDragging || _words is not { } words) return;
        var (x, y) = ((at.X - _pose.TranslateX) / _pose.ScaleX, (at.Y - _pose.TranslateY) / _pose.ScaleY);
        words.Drag(x, y);
        ShowSelection();
    }

    /// <summary>A key goes down somewhere in the window.</summary>
    /// <returns>False when it means nothing to the text.</returns>
    public bool Press(VirtualKey key, Modifiers held)
    {
        if (_words is not { } words) return false;
        var (isChosen, hasKeyboard) = (words.Selected.Count > 0, FocusState != FocusState.Unfocused);
        switch (held, key)
        {
            case (Modifiers.None, VirtualKey.Escape) when isChosen:
                words.Clear();
                break;
            case (Modifiers.Control, VirtualKey.C) when isChosen:
                Copy();
                return true;
            case (Modifiers.Control, VirtualKey.A) when words.HasText:
                words.SelectAll();
                break;
            case (Modifiers.Shift or ControlShift, VirtualKey.Left or VirtualKey.Right) when isChosen:
                words.Extend(key == VirtualKey.Right, held == ControlShift);
                break;
            case (Modifiers.None or Modifiers.Shift, VirtualKey.Tab) when hasKeyboard:
                // Behind the last one the keyboard goes on in the window.
                return Walk(held == Modifiers.None);
            case (Modifiers.None, VirtualKey.Enter) when hasKeyboard && isChosen:
                OpenMenu(words.Offer, Corner());
                return true;
            default:
                return false;
        }
        Touched?.Invoke();
        ShowSelection();
        return true;
    }

    private void Listen()
    {
        _reach.PointerPressed += OnPressed;
        _reach.PointerMoved += OnMoved;
        _reach.PointerReleased += OnReleased;
        _reach.PointerCaptureLost += (_, _) => EndDragging();
        // Otherwise it would be about the picture.
        _reach.DoubleTapped += (_, args) => args.Handled = true;
        ContextRequested += OnContextRequested;
        GotFocus += (_, _) =>
        {
            // Whoever comes with the Tab key is at the first paragraph already, or at the last one.
            if (FocusState == FocusState.Keyboard && _words is { Selected.Count: 0 }) Walk(!Input.Held().HasFlag(Modifiers.Shift));
        };
    }

    // The pointer

    private void OnPressed(object sender, PointerRoutedEventArgs args)
    {
        var point = args.GetCurrentPoint(_ground);
        // A finger may be about to scroll.
        if (_words is not { } words || point.PointerDeviceType == PointerDeviceType.Touch) return;
        if (!point.Properties.IsLeftButtonPressed || IsTakenAt(args)) return;
        args.Handled = true;
        Focus(FocusState.Pointer);
        var pace = new Pace(s_system.DoubleClickTime, Still / Density());
        var time = unchecked((uint)(point.Timestamp / 1000));
        words.Press(point.Position.X, point.Position.Y, time, pace, args.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift));
        IsDragging = _reach.CapturePointer(args.Pointer);
        Touched?.Invoke();
        ShowSelection();
    }

    private void OnMoved(object sender, PointerRoutedEventArgs args)
    {
        if (_words is not { } words) return;
        var at = args.GetCurrentPoint(_ground).Position;
        if (!IsDragging)
        {
            // Without one of its own it is that of whatever is below.
            var cursor = IsTakenAt(args) ? null : words.At(at.X, at.Y) == Pointed.Target ? s_hand : s_letters;
            if (ProtectedCursor != cursor) ProtectedCursor = cursor;
            return;
        }
        args.Handled = true;
        words.Drag(at.X, at.Y);
        ShowSelection();
        Pulled?.Invoke(args);
    }

    private void OnReleased(object sender, PointerRoutedEventArgs args)
    {
        if (!IsDragging || _words is not { } words) return;
        args.Handled = true;
        var at = args.GetCurrentPoint(_ground).Position;
        EndDragging();
        _reach.ReleasePointerCapture(args.Pointer);
        var offer = words.Release(at.X, at.Y);
        ShowSelection();
        if (offer is not null) OpenMenu(offer, at);
    }

    private void EndDragging() => IsDragging = false;

    private bool IsTakenAt(PointerRoutedEventArgs args) => IsTaken?.Invoke(args.GetCurrentPoint(this).Position) == true;

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        if (_words is not { } words) return;
        if (args.TryGetPosition(this, out var place) && IsTaken?.Invoke(place) == true) return;
        if (args.TryGetPosition(_ground, out var at))
        {
            words.Choose(at.X, at.Y);
            Touched?.Invoke();
            ShowSelection();
        }
        else if (words.Selected.Count > 0)
        {
            at = Corner();
        }
        // From the keyboard, and nothing is selected: then it is about the picture.
        else
        {
            return;
        }
        args.Handled = true;
        OpenMenu(words.Offer, at);
    }

    /// <summary>Below the beginning of what is selected, in pixels of the picture.</summary>
    private Point Corner() => _words is { Selected: [var first, ..] } ? new Point(first.Left, first.Bottom) : default;

    // What can be done with it

    private void Copy()
    {
        if (_words?.Chosen is { Length: > 0 } text) Copied?.Invoke(text);
    }

    private void SelectAll()
    {
        _words?.SelectAll();
        ShowSelection();
    }

    private bool Walk(bool isForward)
    {
        if (_words is not { } words || !words.Walk(isForward)) return false;
        Touched?.Invoke();
        ShowSelection();
        if (words.Chosen is { } text) Speaker.Say(this, text);
        if (words.Selected is { Count: > 0 } areas) Reveal(areas);
        return true;
    }

    /// <summary>In a large picture they may be out of sight.</summary>
    private void Reveal(IReadOnlyList<Box> areas)
    {
        var (left, top) = (areas.Min(area => area.Left), areas.Min(area => area.Top));
        var (right, bottom) = (areas.Max(area => area.Right), areas.Max(area => area.Bottom));
        var place = _ground.TransformToVisual(this).TransformBounds(new Rect(left, top, right - left, bottom - top));
        if (Bring is { } bring) bring(place);
        else StartBringIntoView(new BringIntoViewOptions { TargetRect = place, AnimationDesired = !Motion.IsCalm });
    }

    /// <param name="offer">An address or a code. Without one the menu is about what is selected.</param>
    /// <param name="at">In pixels of the picture.</param>
    private void OpenMenu(Offer? offer, Point at)
    {
        var menu = new MenuFlyout();
        if (offer is not null)
        {
            menu.Items.Add(new MenuFlyoutItem { Text = offer.Title, IsEnabled = false });
            menu.Items.Add(new MenuFlyoutSeparator());
            if (offer.Page is { } page) Add("read.open", "\uE8A7", null, () => Computer.Open(page));
        }
        Add("action.copy", "\uE8C8", "Ctrl+C", Copy);
        if (offer is null) Add("read.selectAll", "\uE8B3", "Ctrl+A", SelectAll);
        menu.ShowAt(this, _ground.TransformToVisual(this).TransformPoint(at));

        void Add(string text, string glyph, string? keys, Action perform)
        {
            var item = new MenuFlyoutItem { Text = T(text), Icon = new FontIcon { Glyph = glyph } };
            if (keys is not null) item.KeyboardAcceleratorTextOverride = keys;
            item.Click += (_, _) => perform();
            menu.Items.Add(item);
        }
    }
}
