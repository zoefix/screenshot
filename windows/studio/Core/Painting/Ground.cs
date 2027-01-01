using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Painting;

/// <summary>What is behind the sample in a preview.</summary>
public abstract record Ground
{
    private Ground()
    {
    }

    /// <summary>Nothing at all, as for the pixels that the screen had.</summary>
    public static Ground None { get; } = new Empty();

    /// <summary>The checkerboard that stands for transparency.</summary>
    public static Ground Transparent { get; } = new Checkerboard();

    /// <param name="picture">What was loaded for a backdrop that is one.</param>
    public static Ground Of(OutputLook look, Photo? picture) => look.Backdrop switch
    {
        null => look == new OutputLook() ? None : Transparent,
        Backdrop.Colors colors => new Gradient(colors),
        _ when picture is not null => new Picture(picture),
        // The color that the finished image gets when the picture cannot be read.
        _ => new Gradient(Backdrop.Plain(Backdrop.Missing)),
    };

    public sealed record Empty : Ground;

    public sealed record Checkerboard : Ground;

    public sealed record Gradient(Backdrop.Colors Colors) : Ground;

    public sealed record Picture(Photo Photo) : Ground;
}

/// <summary>8 bit BGRA without gaps between the rows, opaque.</summary>
public sealed class Photo(byte[] pixels, int width, int height)
{
    public byte[] Pixels => pixels;

    public int Width => width;

    public int Height => height;
}
