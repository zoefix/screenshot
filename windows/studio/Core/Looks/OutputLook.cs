using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Looks;

/// <summary>How a finished image looks. Lengths are points. The numbers are those of the app for macOS.</summary>
public sealed record OutputLook
{
    /// <summary>The corners of a system window, as a continuous curve.</summary>
    public const double SystemCornerRadius = 16;

    /// <summary>
    /// The most room that the shadow of a transparent image gets on the left and on the right: as much as a system window has.
    /// </summary>
    public const double MostShadowRoom = 56;

    /// <summary>
    /// Nothing gets longer than this for its ratio. With two pixels for each point it is as much as WebP and HEIC can hold.
    /// </summary>
    public const double LongestSide = 8191;

    public double CornerRadius { get; init; }

    public Shadow? Shadow { get; init; }

    public Backdrop? Backdrop { get; init; }

    /// <summary>At least. How much it is around a certain image depends on the ratio.</summary>
    public Room Room { get; init; }

    /// <summary>Width divided by height of the finished image, or nothing for whatever comes of it.</summary>
    public double? Ratio { get; init; }

    /// <summary>A line of text below the image.</summary>
    public string? Watermark { get; init; }

    /// <summary>The look that the user has set up.</summary>
    public static OutputLook Of(PreferenceModel preferences) => Of(StyleSettings.Of(preferences), preferences.Get(Key.Style));

    public static OutputLook Of(StyleSettings settings, OutputStyle style)
    {
        var shadow = Looks.Shadow.Of(settings.Shadow);
        var radius = settings.FollowsSystemCorners ? SystemCornerRadius : Math.Clamp(settings.CornerRadius, 0, 64);
        switch (style)
        {
            case OutputStyle.Transparent:
                var fitted = shadow?.Reaching(Math.Clamp(settings.ShadowRoom ?? shadow.Reach, 0, MostShadowRoom));
                return new OutputLook
                {
                    CornerRadius = radius, Shadow = fitted, Room = fitted is null ? default : Room.For(fitted),
                };
            case OutputStyle.Backdrop:
                return new OutputLook
                {
                    CornerRadius = radius, Shadow = shadow,
                    Backdrop = Looks.Backdrop.Of(settings.Backdrop, settings.Color, settings.Picture),
                    Room = Room.All(Math.Clamp(settings.Padding, 0, 240)), Ratio = settings.Ratio.Value(),
                    Watermark = Looks.Watermark.Cleaned(settings.Watermark),
                };
            default:
                return new OutputLook();
        }
    }

    /// <summary>The room around an image of this size in points, which has so many pixels in each of them.</summary>
    public Room RoomAround(double width, double height, double scale) => Room.Grown(Ratio, width, height, scale);

    /// <summary>Small images get smaller corners, or they would turn into pills.</summary>
    public double CornerRadiusFor(double width, double height) => Math.Min(CornerRadius, Math.Min(width, height) * 0.13);
}
