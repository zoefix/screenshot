using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.System;

namespace Screenshot.Studio.Movies;

/// <summary>
/// A place on the bar that can be moved: with the mouse or a finger, with the arrow keys by one picture at a time, and with a screen
/// reader.
/// </summary>
internal sealed partial class TrimMark : Compound
{
    /// <summary>It is easier to get hold of than it looks. In points, on both sides.</summary>
    private const double Around = 6;

    private bool _isPulling;

    /// <summary>Between the pointer and the place, from when somebody has taken hold of it.</summary>
    private double _grip;

    /// <param name="face">What it looks like.</param>
    public TrimMark(FrameworkElement face)
    {
        face.Margin = new Thickness(Around, 0, Around, 0);
        Content = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), Children = { face } };
        (IsTabStop, UseSystemFocusVisuals, FocusVisualMargin) = (true, true, new Thickness(Around - 3, -3, Around - 3, -3));
        ProtectedCursor = InputSystemCursor.Create(InputSystemCursorShape.SizeWestEast);
    }

    /// <summary>Somebody pulls at it. Gets where to, in points of the bar, and how far from the place they have taken hold of it.</summary>
    public event Action<double>? Pulled;

    /// <summary>Somebody wants it at another moment. Gets that in seconds.</summary>
    public event Action<double>? Wanted;

    /// <summary>Where it is, in seconds, like everything else here.</summary>
    public double Value { get; private set; }

    public double Least { get; private set; }

    public double Most { get; private set; }

    /// <summary>From one picture to the next.</summary>
    public double Step { get; private set; } = 0.1;

    public void Show(double value, double least, double most, double step)
    {
        var before = Value;
        (Value, Least, Most, Step) = (value, least, most, step);
        // While the movie plays nobody wants to hear every picture.
        if (before != value && FocusState == FocusState.Keyboard && FrameworkElementAutomationPeer.FromElement(this) is TrimMarkPeer peer)
        {
            peer.Tell(before, value);
        }
    }

    /// <param name="left">Of its face, in points of the bar.</param>
    public void Put(double left) => Canvas.SetLeft(this, left - Around);

    /// <summary>As if somebody had pressed a key.</summary>
    public void Move(double second) => Wanted?.Invoke(Math.Clamp(second, Least, Most));

    protected override AutomationPeer OnCreateAutomationPeer() => new TrimMarkPeer(this);

    protected override void OnPointerPressed(PointerRoutedEventArgs args)
    {
        base.OnPointerPressed(args);
        if (!args.GetCurrentPoint(this).Properties.IsLeftButtonPressed) return;
        Focus(FocusState.Pointer);
        _grip = args.GetCurrentPoint(this).Position.X - ActualWidth / 2;
        _isPulling = CapturePointer(args.Pointer);
        args.Handled = true;
    }

    protected override void OnPointerMoved(PointerRoutedEventArgs args)
    {
        base.OnPointerMoved(args);
        if (!_isPulling) return;
        Pulled?.Invoke(args.GetCurrentPoint((UIElement)VisualTreeHelper.GetParent(this)).Position.X - _grip);
        args.Handled = true;
    }

    protected override void OnPointerReleased(PointerRoutedEventArgs args)
    {
        base.OnPointerReleased(args);
        ReleasePointerCapture(args.Pointer);
    }

    protected override void OnPointerCaptureLost(PointerRoutedEventArgs args)
    {
        base.OnPointerCaptureLost(args);
        _isPulling = false;
    }

    protected override void OnKeyDown(KeyRoutedEventArgs args)
    {
        base.OnKeyDown(args);
        var held = Input.Held();
        if (args.Handled || held is not (Modifiers.None or Modifiers.Shift)) return;
        // With the Shift key it goes ten pictures at a time.
        var step = held == Modifiers.Shift ? 10 * Step : Step;
        double? wanted = args.Key switch
        {
            VirtualKey.Left or VirtualKey.Down => Value - step,
            VirtualKey.Right or VirtualKey.Up => Value + step,
            VirtualKey.PageDown => Value - 1,
            VirtualKey.PageUp => Value + 1,
            VirtualKey.Home => Least,
            VirtualKey.End => Most,
            _ => null,
        };
        if (wanted is not { } second) return;
        args.Handled = true;
        Move(second);
    }
}

/// <summary>Tells screen readers where it is, and moves it for them.</summary>
internal sealed partial class TrimMarkPeer : FrameworkElementAutomationPeer, IRangeValueProvider, IValueProvider
{
    private readonly TrimMark _mark;

    public TrimMarkPeer(TrimMark mark)
        : base(mark) => _mark = mark;

    public bool IsReadOnly => !_mark.IsEnabled;

    public double Minimum => _mark.Least;

    public double Maximum => _mark.Most;

    public double SmallChange => _mark.Step;

    public double LargeChange => 1;

    double IRangeValueProvider.Value => _mark.Value;

    /// <summary>Minutes and seconds are easier to understand than a number.</summary>
    string IValueProvider.Value => MovieTimes.Text(_mark.Value);

    /// <summary>It is somewhere else now.</summary>
    public void Tell(double before, double now)
    {
        RaisePropertyChangedEvent(RangeValuePatternIdentifiers.ValueProperty, before, now);
        RaisePropertyChangedEvent(ValuePatternIdentifiers.ValueProperty, MovieTimes.Text(before), MovieTimes.Text(now));
    }

    void IRangeValueProvider.SetValue(double value) => _mark.Move(value);

    void IValueProvider.SetValue(string value)
    {
        // Nobody types times here.
    }

    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Slider;

    protected override string GetClassNameCore() => nameof(TrimMark);

    protected override AutomationOrientation GetOrientationCore() => AutomationOrientation.Horizontal;

    protected override object? GetPatternCore(PatternInterface patternInterface) =>
        patternInterface is PatternInterface.RangeValue or PatternInterface.Value ? this : base.GetPatternCore(patternInterface);
}
