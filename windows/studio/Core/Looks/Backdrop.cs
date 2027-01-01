using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Looks;

/// <summary>What lies behind an image in the backdrop style.</summary>
public abstract record Backdrop
{
    private Backdrop()
    {
    }

    /// <summary>Takes the place of a picture that cannot be read.</summary>
    public static Rgb Missing { get; } = Rgb.Of(0x3A3D46);

    /// <summary>For a single color that makes no sense.</summary>
    private static Rgb Pale { get; } = Rgb.Of(0xE8ECF4);

    /// <param name="solid"><c>#RRGGBB</c></param>
    /// <param name="picture">The name of one of the user's own.</param>
    public static Backdrop Of(BackdropChoice choice, string? solid, string? picture) => choice switch
    {
        BackdropChoice.Dawn => Blend(0x8CA8FA, 0xC7A8F5, 0xFFC2B3),
        BackdropChoice.Dusk => Blend(0x2B2B5F, 0x6C468E, 0xE37A6C),
        BackdropChoice.Mist => Blend(0xCDE6EC, 0xBAD5EA, 0xDCE1F5),
        BackdropChoice.Graphite => Blend(0x2B2D34, 0x3A3D46, 0x4B4F5A),
        BackdropChoice.Paper => Blend(0xFAF8F4, 0xF4F1EB, 0xECE8E0),
        BackdropChoice.Wallpaper => new Wallpaper(),
        BackdropChoice.Picture => new Picture(picture ?? ""),
        _ => Plain(Rgb.Parse(solid) ?? Pale),
    };

    public static Colors Plain(Rgb color) => new(color, color, color);

    private static Colors Blend(uint first, uint middle, uint last) => new(Rgb.Of(first), Rgb.Of(middle), Rgb.Of(last));

    /// <summary>A gradient with its colors at 0, 0.52 and 1.</summary>
    public sealed record Colors(Rgb First, Rgb Middle, Rgb Last) : Backdrop
    {
        public const double MiddlePosition = 0.52;

        /// <summary>In degrees, clockwise. 0 runs left to right.</summary>
        public const double Angle = 40;

        /// <summary>The same everywhere.</summary>
        public bool IsPlain => First == Middle && Middle == Last;
    }

    /// <summary>The picture on the desktop.</summary>
    public sealed record Wallpaper : Backdrop;

    /// <param name="Name">Of a file in the folder of the backdrops, without its extension.</param>
    public sealed record Picture(string Name) : Backdrop;
}
