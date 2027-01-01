using Screenshot.Studio.Looks;

namespace Screenshot.Studio.History;

/// <summary>What the finished image of a capture measures. That is known before there is one, so nothing jumps when it arrives.</summary>
/// <param name="Width">With the look around it, in points, like the height.</param>
/// <param name="PixelsPerPoint">Of the finished image, if all of it is there.</param>
public readonly record struct PicturePlan(double Width, double Height, double PixelsPerPoint, bool IsLong)
{
    /// <summary>Compared with the size that it had on the screen.</summary>
    private const double Closest = 4;

    /// <summary>The corners of a window that an image brings along, in points.</summary>
    private const double WindowCorners = 8;

    /// <summary>A graphics card takes no picture with a longer side.</summary>
    private const double LongestSide = 16_000;

    private const double MostPixels = 16_000_000;

    /// <param name="width">Of the image without the look around it, in pixels, like the height.</param>
    /// <param name="isReduced">Finished images only have one pixel for each point.</param>
    public static PicturePlan Of(CaptureEntry entry, int width, int height, OutputLook look, bool isReduced)
    {
        var (wide, high) = (Math.Max(width, 1) / entry.Scale, Math.Max(height, 1) / entry.Scale);
        var room = look.RoomAround(wide, high, entry.Scale);
        var density = isReduced ? Math.Min(entry.Scale, 1) : entry.Scale;
        return new PicturePlan(wide + room.Left + room.Right, high + room.Top + room.Bottom, density, entry.Kind == CaptureKind.Long);
    }

    /// <summary>Where the image itself is in the finished one, in points. Everything around it belongs to the look.</summary>
    public static Box PlaceOf(CaptureEntry entry, int width, int height, OutputLook look)
    {
        var (wide, high) = (Math.Max(width, 1) / entry.Scale, Math.Max(height, 1) / entry.Scale);
        var room = look.RoomAround(wide, high, entry.Scale);
        return new Box(room.Left, room.Top, wide, high);
    }

    /// <summary>How round the corners of the image itself are, in its pixels.</summary>
    /// <param name="width">Of what somebody has made of it, in pixels, like the height.</param>
    public static double CornersOf(CaptureEntry entry, int width, int height, OutputLook look)
    {
        // Whoever turns or crops the image of a window cuts off the corners that it had.
        var isWhole = (width, height) == (entry.Width, entry.Height);
        var (wide, high) = (Math.Max(width, 1) / entry.Scale, Math.Max(height, 1) / entry.Scale);
        return (entry.IsShaped && isWhole ? WindowCorners : look.CornerRadiusFor(wide, high)) * entry.Scale;
    }

    /// <summary>
    /// How large it is shown before anybody has zoomed, compared with its size on the screen. Of a long image only the short side has to fit
    /// in.
    /// </summary>
    public double Fitting((double Width, double Height) room)
    {
        var (across, down) = (room.Width / Width, room.Height / Height);
        return Math.Clamp(IsLong ? Math.Max(across, down) : Math.Min(across, down), 0.01, 1);
    }

    /// <summary>How many times larger than that it can be looked at.</summary>
    public static double MostZoom(double fitting) => Math.Max(Closest / fitting, 1);

    /// <summary>As many pixels as it takes to look sharp at this size, but no more than there are.</summary>
    /// <param name="density">Pixels that the screen has for each point of the image.</param>
    public (int Width, int Height) PixelsFor(double density)
    {
        var most = Math.Min(LongestSide / Math.Max(Width, Height), Math.Sqrt(MostPixels / (Width * Height)));
        var factor = Math.Min(Math.Min(density, PixelsPerPoint), most);
        return (Math.Max((int)Math.Round(Width * factor), 1), Math.Max((int)Math.Round(Height * factor), 1));
    }

    /// <summary>
    /// Whether a picture with so many pixels has to be read again to look sharp. A little more or less is not worth it, and neither is a
    /// picture that is too sharp.
    /// </summary>
    public bool NeedsMore(int pixels, double density) => PixelsFor(density).Width > pixels * 1.1;
}
