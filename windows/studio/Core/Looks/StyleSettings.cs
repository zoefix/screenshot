using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Looks;

/// <summary>What the settings say about corners, shadow and backdrop. Together with a style it makes a look.</summary>
public sealed record StyleSettings
{
    public bool FollowsSystemCorners { get; init; }

    public double CornerRadius { get; init; }

    public ShadowChoice Shadow { get; init; }

    /// <summary>
    /// Of a transparent image, on the left and on the right. Null where nobody could choose yet: as much as the shadow takes by itself.
    /// </summary>
    public double? ShadowRoom { get; init; }

    public BackdropChoice Backdrop { get; init; }

    /// <summary><c>#RRGGBB</c>, only for a backdrop of a single color.</summary>
    public string? Color { get; init; }

    /// <summary>The name of one of the user's own pictures, only for a backdrop that is one.</summary>
    public string? Picture { get; init; }

    public double Padding { get; init; }

    public OutputRatio Ratio { get; init; }

    /// <summary>As the user has typed it.</summary>
    public string Watermark { get; init; } = "";

    /// <summary>Whether the backdrop has what it needs. What was stored may be anything.</summary>
    internal bool IsComplete => Backdrop switch
    {
        BackdropChoice.Solid => Rgb.Parse(Color) is not null,
        BackdropChoice.Picture => Guid.TryParseExact(Picture, "D", out _),
        _ => true,
    };

    public static StyleSettings Of(PreferenceModel preferences)
    {
        var backdrop = preferences.Get(Key.Backdrop);
        return new StyleSettings
        {
            FollowsSystemCorners = preferences.Get(Key.FollowSystemCorners),
            CornerRadius = preferences.Get(Key.CornerRadius),
            Shadow = preferences.Get(Key.Shadow),
            ShadowRoom = preferences.Get(Key.ShadowRoom),
            Backdrop = backdrop,
            Color = backdrop == BackdropChoice.Solid ? preferences.Get(Key.BackdropColor) : null,
            Picture = backdrop == BackdropChoice.Picture ? preferences.Get(Key.BackdropPicture) : null,
            Padding = preferences.Get(Key.BackdropPadding),
            Ratio = preferences.Get(Key.Ratio),
            Watermark = preferences.Get(Key.Watermark),
        };
    }

    /// <summary>What the user has chosen stays as it is where these settings have nothing.</summary>
    public void StoreIn(PreferenceModel preferences)
    {
        preferences.Set(Key.FollowSystemCorners, FollowsSystemCorners);
        preferences.Set(Key.CornerRadius, CornerRadius);
        preferences.Set(Key.Shadow, Shadow);
        if (ShadowRoom is { } room) preferences.Set(Key.ShadowRoom, room);
        if (Color is { } color) preferences.Set(Key.BackdropColor, color);
        if (Picture is { } picture) preferences.Set(Key.BackdropPicture, picture);
        preferences.Set(Key.Backdrop, Backdrop);
        preferences.Set(Key.BackdropPadding, Padding);
        preferences.Set(Key.Ratio, Ratio);
        preferences.Set(Key.Watermark, Watermark);
    }
}
