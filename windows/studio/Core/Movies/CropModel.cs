using Screenshot.Studio.Editor;

namespace Screenshot.Studio.Movies;

/// <summary>What is going to be left of every picture, while somebody is still choosing. Everything is in pixels of the movie.</summary>
/// <param name="area">What is left so far.</param>
public sealed class CropModel(PixelArea area, int width, int height)
{
    /// <summary>In pixels. What is smaller is hard to find again, and hardly any encoder takes it.</summary>
    private const double Least = 16;

    private readonly CropFrame _frame = new(
        new CropBox(area.Left, area.Top, area.Width, area.Height), new CropBox(0, 0, Floor(width), Floor(height)));

    public event Action? Changed;

    /// <summary>One of <see cref="CropRatios.All"/>.</summary>
    public string Ratio { get; private set; } = CropRatios.All[0];

    /// <summary>On even numbers, because two pixels in each direction share their color in a movie.</summary>
    public PixelArea Area
    {
        get
        {
            var (box, bounds) = (_frame.Area, _frame.Bounds);
            var (left, top) = (Math.Min(Even(box.X), (int)bounds.Right - 2), Math.Min(Even(box.Y), (int)bounds.Bottom - 2));
            return new PixelArea(
                left, top, Math.Max(Math.Min(Even(box.Right), (int)bounds.Right) - left, 2),
                Math.Max(Math.Min(Even(box.Bottom), (int)bounds.Bottom) - top, 2));
        }
    }

    /// <summary>Nothing is going to be cut off, except perhaps for a single line of pixels at an edge.</summary>
    public bool IsWhole => Area == new PixelArea(0, 0, (int)_frame.Bounds.Width, (int)_frame.Bounds.Height);

    /// <summary>The largest area of these proportions that fits into the current one, in its middle.</summary>
    public void Choose(string ratio)
    {
        Ratio = ratio;
        if (Shape is { } shape)
        {
            var box = _frame.Area;
            var wide = Math.Min(box.Width, box.Height * shape);
            var high = wide / shape;
            _frame.Select(new CropBox(box.X + (box.Width - wide) / 2, box.Y + (box.Height - high) / 2, wide, high));
        }
        Changed?.Invoke();
    }

    public void Reset()
    {
        Ratio = CropRatios.All[0];
        _frame.Select(_frame.Bounds);
        Changed?.Invoke();
    }

    /// <summary>What the pointer would pull at a place. Null for nothing, or for the area as a whole.</summary>
    /// <param name="reach">How near it has to be.</param>
    public CropHandle? At(double x, double y, double reach) => _frame.At(x, y, reach);

    public bool Contains(double x, double y) => _frame.Area.Contains(x, y);

    /// <returns>False outside of the area.</returns>
    public bool Press(double x, double y, double reach) => _frame.Press(x, y, reach);

    public void Drag(double x, double y, bool keepsShape, bool isCentered)
    {
        _frame.Drag(x, y, keepsShape || Shape is not null, isCentered);
        Changed?.Invoke();
    }

    public void Release() => _frame.Release();

    public void Nudge(double dx, double dy)
    {
        _frame.Nudge(dx, dy);
        Changed?.Invoke();
    }

    /// <summary>Moves the right and the bottom side. With a shape both of them go along.</summary>
    public void Grow(double dx, double dy)
    {
        var (box, bounds) = (_frame.Area, _frame.Bounds);
        if (Shape is { } shape)
        {
            var most = Math.Min(bounds.Right - box.X, (bounds.Bottom - box.Y) * shape);
            var wide = Math.Min(Math.Max(box.Width + dx + dy * shape, Least), most);
            _frame.Select(box with { Width = wide, Height = wide / shape });
        }
        else
        {
            _frame.Grow(dx, dy, Least);
        }
        Changed?.Invoke();
    }

    /// <summary>Width divided by height, or null for any.</summary>
    private double? Shape => Ratio switch
    {
        "original" => _frame.Bounds.Width / _frame.Bounds.Height,
        "square" => 1,
        "four-three" => 4.0 / 3,
        "three-two" => 3.0 / 2,
        "wide" => 16.0 / 9,
        "tall" => 9.0 / 16,
        _ => null,
    };

    private static int Even(double pixels) => (int)Math.Round(pixels / 2, MidpointRounding.AwayFromZero) * 2;

    /// <summary>A movie from elsewhere may have a line of pixels more.</summary>
    private static int Floor(int pixels) => Math.Max(pixels / 2 * 2, 2);
}
