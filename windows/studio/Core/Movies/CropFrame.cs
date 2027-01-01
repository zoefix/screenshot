namespace Screenshot.Studio.Movies;

/// <summary>A rectangle whose sides may be anywhere, as long as somebody still pulls at them.</summary>
public readonly record struct CropBox(double X, double Y, double Width, double Height)
{
    public double Right => X + Width;

    public double Bottom => Y + Height;

    public bool Contains(double x, double y) => x >= X && x <= Right && y >= Y && y <= Bottom;

    /// <summary>What both have in common, or null when that is nothing.</summary>
    public CropBox? Shared(CropBox other)
    {
        var (x, y) = (Math.Max(X, other.X), Math.Max(Y, other.Y));
        var (width, height) = (Math.Min(Right, other.Right) - x, Math.Min(Bottom, other.Bottom) - y);
        return width > 0 && height > 0 ? new CropBox(x, y, width, height) : null;
    }
}

/// <summary>The sides that follow the pointer.</summary>
/// <param name="Across">-1 is left, 1 is right, and 0 is none of them.</param>
/// <param name="Down">-1 is the top, 1 is the bottom, and 0 is none of them.</param>
public readonly record struct CropHandle(int Across, int Down);

/// <summary>
/// An area that somebody moves and resizes within a picture, by the same rules as in the editor for images (windows/editor/src/area.rs).
/// </summary>
public sealed class CropFrame(CropBox area, CropBox bounds)
{
    private static readonly CropHandle[] s_corners = [new(-1, -1), new(1, -1), new(1, 1), new(-1, 1)];

    private (CropHandle? Handle, double X, double Y, CropBox Original)? _drag;

    public CropBox Area { get; private set; } = area.Shared(bounds) ?? bounds;

    public CropBox Bounds => bounds;

    public void Select(CropBox wanted)
    {
        Area = wanted.Shared(bounds) ?? Area;
        _drag = null;
    }

    /// <summary>What is at a place: corners first, and then the sides. In a tiny area the sides leave room for moving it.</summary>
    /// <param name="reach">How near it has to be.</param>
    public CropHandle? At(double x, double y, double reach)
    {
        foreach (var corner in s_corners)
        {
            var (dx, dy) = (x - (corner.Across < 0 ? Area.X : Area.Right), y - (corner.Down < 0 ? Area.Y : Area.Bottom));
            if (Math.Sqrt(dx * dx + dy * dy) <= reach) return corner;
        }
        var near = reach / 2;
        if (!new CropBox(Area.X - near, Area.Y - near, Area.Width + reach, Area.Height + reach).Contains(x, y)) return null;
        var limit = Math.Min(near, Math.Min(Area.Width, Area.Height) / 4);
        (CropHandle Handle, double Distance)[] sides =
        [
            (new(-1, 0), Math.Abs(x - Area.X)), (new(1, 0), Math.Abs(x - Area.Right)),
            (new(0, -1), Math.Abs(y - Area.Y)), (new(0, 1), Math.Abs(y - Area.Bottom)),
        ];
        var nearest = sides.MinBy(side => side.Distance);
        return nearest.Distance <= limit ? nearest.Handle : null;
    }

    /// <returns>False outside of the area.</returns>
    public bool Press(double x, double y, double reach)
    {
        var handle = At(x, y, reach);
        _drag = handle is not null || Area.Contains(x, y) ? (handle, x, y, Area) : null;
        return _drag is not null;
    }

    public void Drag(double x, double y, bool keepsShape, bool isCentered)
    {
        if (_drag is not { } drag) return;
        (x, y) = (Math.Clamp(x, bounds.X, bounds.Right), Math.Clamp(y, bounds.Y, bounds.Bottom));
        Area = drag.Handle is { } handle
            ? Resized(drag.Original, handle, x, y, keepsShape, isCentered) ?? Area
            : Moved(drag.Original, x - drag.X, y - drag.Y);
    }

    public void Release() => _drag = null;

    public void Nudge(double dx, double dy) => Area = Moved(Area, dx, dy);

    /// <summary>Moves the right and the bottom side.</summary>
    public void Grow(double dx, double dy, double least) => Area = Area with
    {
        Width = Math.Min(Math.Max(Area.Width + dx, least), bounds.Right - Area.X),
        Height = Math.Min(Math.Max(Area.Height + dy, least), bounds.Bottom - Area.Y),
    };

    private CropBox Moved(CropBox box, double dx, double dy) => box with
    {
        X = Math.Max(Math.Min(box.X + dx, bounds.Right - box.Width), bounds.X),
        Y = Math.Max(Math.Min(box.Y + dy, bounds.Bottom - box.Height), bounds.Y),
    };

    private CropBox? Resized(CropBox original, CropHandle handle, double x, double y, bool keepsShape, bool isCentered)
    {
        var (left, right) = Along(handle.Across, original.X, original.Right, x);
        var (top, bottom) = Along(handle.Down, original.Y, original.Bottom, y);
        var box = new CropBox(Math.Min(left, right), Math.Min(top, bottom), Math.Abs(right - left), Math.Abs(bottom - top));
        if (!keepsShape || original.Width <= 0 || original.Height <= 0) return box.Shared(bounds);
        var shaped = Shaped(box, original.Width / original.Height, handle);
        return Fitted(shaped, Anchor(handle.Across), Anchor(handle.Down));

        // The side that is pulled, and the one that stays or goes the other way.
        (double, double) Along(int step, double low, double high, double to) => step switch
        {
            -1 => (to, isCentered ? low + high - to : high),
            1 => (isCentered ? low + high - to : low, to),
            _ => (low, high),
        };

        double Anchor(int step) => isCentered ? 0.5 : (1 - step) / 2.0;
    }

    /// <summary>
    /// Makes the area as much smaller as it takes to be inside of the bounds without another shape. The anchor is the point of it that
    /// stays where it is, as a share.
    /// </summary>
    private CropBox? Fitted(CropBox box, double across, double down)
    {
        var (fixedX, fixedY) = (box.X + box.Width * across, box.Y + box.Height * down);
        var factor = Math.Min(
            Math.Min(Share(fixedX - bounds.X, bounds.Right - fixedX, box.Width, across),
                Share(fixedY - bounds.Y, bounds.Bottom - fixedY, box.Height, down)),
            1);
        var (width, height) = (box.Width * factor, box.Height * factor);
        return new CropBox(fixedX - width * across, fixedY - height * down, width, height).Shared(bounds);

        static double Share(double low, double high, double length, double part)
        {
            if (length <= 0) return 1;
            var before = part > 0 ? low / (length * part) : double.PositiveInfinity;
            var after = part < 1 ? high / (length * (1 - part)) : double.PositiveInfinity;
            return Math.Max(Math.Min(before, after), 0);
        }
    }

    /// <summary>The same area with a shape, which is its width divided by its height. The side opposite of the handle stays.</summary>
    private static CropBox Shaped(CropBox box, double shape, CropHandle handle)
    {
        var followsWidth = handle.Down == 0 || (handle.Across != 0 && box.Width / shape > box.Height);
        var (width, height) = followsWidth ? (box.Width, box.Width / shape) : (box.Height * shape, box.Height);
        return new CropBox(
            Along(handle.Across, box.X, box.Width, width), Along(handle.Down, box.Y, box.Height, height), width, height);

        static double Along(int step, double low, double before, double now) => step switch
        {
            -1 => low + before - now,
            1 => low,
            _ => low + (before - now) / 2,
        };
    }
}
