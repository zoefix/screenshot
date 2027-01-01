using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Windows.Foundation;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;
using XamlPath = Microsoft.UI.Xaml.Shapes.Path;

namespace Screenshot.Studio.Movies;

/// <summary>
/// Lies over the whole picture of a movie while somebody chooses what is left of it. Looks and works as in the editor for images.
/// </summary>
internal sealed partial class CropView : Compound
{
    /// <summary>How near to an edge somebody has to be to pull at it, in points. So much of this view is beyond the picture.</summary>
    public const double Reach = 14;

    /// <summary>Of the lines in the corners, which begin a little outside of the area.</summary>
    private const double Angle = 20;
    private const double Out = 1.5;

    private readonly GeometryGroup _dark = new() { FillRule = FillRule.EvenOdd };
    private readonly RectangleGeometry _whole = new();
    private readonly RectangleGeometry _part = new();
    private readonly XamlPath _thirds = Line(0.45, 0.75);
    private readonly XamlPath _edge = Line(0.9, 1);
    private readonly XamlPath _under = Line(0.5, 6, isDark: true);
    private readonly XamlPath _brackets = Line(1, 4);

    private CropModel? _crop;

    /// <summary>Points for each pixel of the movie.</summary>
    private double _zoom = 1;
    private bool _isPulling;
    private InputSystemCursorShape? _cursor;

    public CropView()
    {
        _dark.Children.Add(_whole);
        _dark.Children.Add(_part);
        var shade = new XamlPath { Style = Look("TextShadeStyle"), Data = _dark, Opacity = 1 };
        var canvas = new Canvas { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        foreach (var part in new[] { shade, _thirds, _edge, _under, _brackets }) canvas.Children.Add(part);
        Content = canvas;
        (IsTabStop, UseSystemFocusVisuals, Visibility) = (true, true, Visibility.Collapsed);
        DoubleTapped += (_, args) =>
        {
            args.Handled = true;
            Ended?.Invoke(true);
        };
    }

    /// <summary>Somebody has finished. Gets whether what is left counts.</summary>
    public event Action<bool>? Ended;

    /// <summary>In the language that it is now.</summary>
    public void Speak() => AutomationProperties.SetName(this, T("editor.crop"));

    /// <param name="crop">Null while nobody is cropping.</param>
    /// <param name="zoom">Points for each pixel of the movie.</param>
    public void Show(CropModel? crop, double zoom)
    {
        var hasBegun = crop is not null && _crop is null;
        (_crop, _zoom) = (crop, zoom);
        Visibility = crop is null ? Visibility.Collapsed : Visibility.Visible;
        if (crop is null)
        {
            _isPulling = false;
            return;
        }
        Draw(crop);
        if (!hasBegun) return;
        UpdateLayout();
        // The arrow keys work at once, and nobody has walked here.
        Focus(FocusState.Pointer);
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new CropViewPeer(this);

    protected override void OnPointerPressed(PointerRoutedEventArgs args)
    {
        base.OnPointerPressed(args);
        if (_crop is not { } crop || !args.GetCurrentPoint(this).Properties.IsLeftButtonPressed) return;
        Focus(FocusState.Pointer);
        var (x, y) = At(args);
        _isPulling = crop.Press(x, y, Reach / _zoom) && CapturePointer(args.Pointer);
        args.Handled = true;
    }

    protected override void OnPointerMoved(PointerRoutedEventArgs args)
    {
        base.OnPointerMoved(args);
        if (_crop is not { } crop) return;
        var (x, y) = At(args);
        if (_isPulling)
        {
            var held = Input.Held();
            crop.Drag(x, y, held.HasFlag(Modifiers.Shift), held.HasFlag(Modifiers.Alt));
            args.Handled = true;
        }
        else
        {
            Wear(crop.At(x, y, Reach / _zoom) is { } handle ? ShapeFor(handle)
                : crop.Contains(x, y) ? InputSystemCursorShape.SizeAll
                : InputSystemCursorShape.Arrow);
        }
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
        _crop?.Release();
    }

    protected override void OnKeyDown(KeyRoutedEventArgs args)
    {
        base.OnKeyDown(args);
        if (_crop is not { } crop || args.Handled) return;
        var held = Input.Held();
        // Two pixels share their color, so less than that would change nothing.
        var step = held.HasFlag(Modifiers.Shift) ? 20 : 2;
        (double X, double Y)? way = args.Key switch
        {
            VirtualKey.Left => (-step, 0),
            VirtualKey.Right => (step, 0),
            VirtualKey.Up => (0, -step),
            VirtualKey.Down => (0, step),
            _ => null,
        };
        if (args.Key == VirtualKey.Enter)
        {
            Ended?.Invoke(true);
        }
        else if (way is { } to)
        {
            if (held.HasFlag(Modifiers.Control)) crop.Grow(to.X, to.Y);
            else crop.Nudge(to.X, to.Y);
            Speaker.Say(this, AutomationProperties.GetItemStatus(this));
        }
        else
        {
            return;
        }
        args.Handled = true;
    }

    private static InputSystemCursorShape ShapeFor(CropHandle handle) => (handle.Across, handle.Down) switch
    {
        (0, _) => InputSystemCursorShape.SizeNorthSouth,
        (_, 0) => InputSystemCursorShape.SizeWestEast,
        var (across, down) when across == down => InputSystemCursorShape.SizeNorthwestSoutheast,
        _ => InputSystemCursorShape.SizeNortheastSouthwest,
    };

    private void Wear(InputSystemCursorShape shape)
    {
        if (_cursor == shape) return;
        _cursor = shape;
        ProtectedCursor = InputSystemCursor.Create(shape);
    }

    /// <summary>In pixels of the movie.</summary>
    private (double X, double Y) At(PointerRoutedEventArgs args)
    {
        var place = args.GetCurrentPoint(this).Position;
        return ((place.X - Reach) / _zoom, (place.Y - Reach) / _zoom);
    }

    private void Draw(CropModel crop)
    {
        var area = crop.Area;
        var part = new Rect(Reach + area.Left * _zoom, Reach + area.Top * _zoom, area.Width * _zoom, area.Height * _zoom);
        _whole.Rect = new Rect(Reach, Reach, Math.Max(Width - 2 * Reach, 0), Math.Max(Height - 2 * Reach, 0));
        _part.Rect = part;
        _edge.Data = new RectangleGeometry { Rect = part };

        var thirds = new GeometryGroup();
        foreach (var share in new[] { 1 / 3.0, 2 / 3.0 })
        {
            var (x, y) = (part.X + part.Width * share, part.Y + part.Height * share);
            thirds.Children.Add(new LineGeometry { StartPoint = new Point(x, part.Top), EndPoint = new Point(x, part.Bottom) });
            thirds.Children.Add(new LineGeometry { StartPoint = new Point(part.Left, y), EndPoint = new Point(part.Right, y) });
        }
        _thirds.Data = thirds;
        // Each of them needs its own, because a geometry belongs to a single shape.
        (_under.Data, _brackets.Data) = (Brackets(part), Brackets(part));
        AutomationProperties.SetItemStatus(this, FormattableString.Invariant($"{area.Width} × {area.Height}"));
    }

    /// <summary>Angles in the corners and short bars in the middle of the sides, which is where people pull.</summary>
    private static PathGeometry Brackets(Rect area)
    {
        var (left, top, right, bottom) = (area.Left - Out, area.Top - Out, area.Right + Out, area.Bottom + Out);
        var length = Math.Min(Angle, Math.Min(right - left, bottom - top) / 3);
        var (x, y, half) = ((left + right) / 2, (top + bottom) / 2, length / 2);
        var geometry = new PathGeometry();
        foreach (var (dx, dy) in new[] { (1, 1), (-1, 1), (-1, -1), (1, -1) })
        {
            var corner = new Point(dx > 0 ? left : right, dy > 0 ? top : bottom);
            Add(new Point(corner.X + length * dx, corner.Y), corner, new Point(corner.X, corner.Y + length * dy));
        }
        Add(new Point(x - half, top), new Point(x + half, top));
        Add(new Point(x - half, bottom), new Point(x + half, bottom));
        Add(new Point(left, y - half), new Point(left, y + half));
        Add(new Point(right, y - half), new Point(right, y + half));
        return geometry;

        void Add(Point start, params ReadOnlySpan<Point> others)
        {
            var figure = new PathFigure { StartPoint = start };
            foreach (var point in others) figure.Segments.Add(new LineSegment { Point = point });
            geometry.Figures.Add(figure);
        }
    }

    private static XamlPath Line(double opacity, double thickness, bool isDark = false) => new()
    {
        Stroke = new SolidColorBrush(isDark ? Microsoft.UI.Colors.Black : Microsoft.UI.Colors.White), Opacity = opacity,
        StrokeThickness = thickness, IsHitTestVisible = false,
    };
}

/// <summary>Tells screen readers that there is something to crop. The size of what is left is its status.</summary>
internal sealed partial class CropViewPeer(CropView view) : FrameworkElementAutomationPeer(view)
{
    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Custom;

    protected override string GetLocalizedControlTypeCore() => T("movie.picture");

    protected override string GetClassNameCore() => nameof(CropView);

    protected override bool IsControlElementCore() => true;

    protected override bool IsContentElementCore() => true;
}
