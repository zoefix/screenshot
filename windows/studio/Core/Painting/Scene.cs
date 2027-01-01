using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Painting;

/// <summary>What a preview shows at one moment.</summary>
/// <param name="From">The ground of the look before, as long as one turns into the next.</param>
/// <param name="Share">From 0 to 1: how much there is of the new ground already.</param>
public readonly record struct Scene(Pose Pose, Ground From, Ground To, double Share, Paper Paper, Rgb Accent);

/// <summary>Room for pixels: 8 bit BGRA, premultiplied, without gaps between the rows.</summary>
/// <param name="density">Pixels for each point of the preview.</param>
public readonly unsafe struct Sheet(byte* pixels, int width, int height, double density)
{
    public byte* Pixels => pixels;

    public int Width => width;

    public int Height => height;

    public double Density => density;

    public Span<byte> Bytes => new(pixels, checked(width * height * 4));
}

/// <summary>Where a finished image is in a preview, in pixels.</summary>
/// <param name="Edge">The lower edge of the sample, below which there is only backdrop.</param>
/// <param name="Scale">Pixels for each point of the finished image.</param>
public readonly record struct Placement(int Left, int Top, int Width, int Height, int Edge, double Scale);

/// <summary>The shades of a preview, which depend on the theme.</summary>
public sealed record Paper(byte Light, byte Dark, byte Outline, double OutlineOpacity)
{
    public static Paper OfDay { get; } = new(255, 236, 0, 0.1);

    public static Paper OfNight { get; } = new(79, 64, 255, 0.1);
}
