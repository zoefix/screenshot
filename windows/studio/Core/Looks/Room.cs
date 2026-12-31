namespace Screenshot.Studio.Looks;

/// <summary>What is around an image, in points.</summary>
public readonly record struct Room(double Top, double Left, double Bottom, double Right)
{
    public static Room All(double value) => new(value, value, value, value);

    /// <summary>Just enough for a shadow.</summary>
    public static Room For(Shadow shadow) => new(
        Math.Max(0, shadow.Reach - shadow.OffsetY), shadow.Reach, shadow.Reach + shadow.OffsetY, shadow.Reach);

    /// <summary>
    /// With as much more on two opposite sides as the finished image needs for its ratio, in whole pixels and on both sides the same, so
    /// that the image stays in the middle. An image that is so long that no format could hold the result keeps its own shape.
    /// </summary>
    /// <param name="width">Of the image, in points.</param>
    /// <param name="scale">Pixels in each point.</param>
    public Room Grown(double? ratio, double width, double height, double scale)
    {
        if (ratio is not { } wanted || !double.IsFinite(wanted) || wanted <= 0 || scale <= 0) return this;
        var wide = Pixels(Left) + Pixels(width) + Pixels(Right);
        var high = Pixels(Top) + Pixels(height) + Pixels(Bottom);
        var across = Rounded(Math.Max(high * wanted - wide, 0) / 2);
        var down = Rounded(Math.Max(wide / wanted - high, 0) / 2);
        if (Math.Max(wide + 2 * across, high + 2 * down) > OutputLook.LongestSide * scale) return this;
        return new Room(
            (Pixels(Top) + down) / scale, (Pixels(Left) + across) / scale,
            (Pixels(Bottom) + down) / scale, (Pixels(Right) + across) / scale);

        double Pixels(double points) => Rounded(points * scale);
    }

    /// <summary>Halves go away from zero, as in the core.</summary>
    private static double Rounded(double value) => Math.Round(value, MidpointRounding.AwayFromZero);
}
