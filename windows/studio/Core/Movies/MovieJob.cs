using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Movies;

/// <summary>A part of a picture, in its pixels.</summary>
public readonly record struct PixelArea(int Left, int Top, int Width, int Height);

/// <summary>What is to be made of a movie. Without any changes it stays as it is, except for its format.</summary>
public sealed record MovieJob
{
    /// <summary>The part to keep, in seconds. Null keeps everything from the beginning.</summary>
    public double? Start { get; init; }

    /// <summary>Null keeps everything until the end.</summary>
    public double? End { get; init; }

    /// <summary>The part of the picture to keep.</summary>
    public PixelArea? Crop { get; init; }

    /// <summary>2 plays twice as fast. The pitch of the sound stays the same.</summary>
    public double Speed { get; init; } = 1;

    /// <summary>For each sound, from 0 to 2. Those beyond the end of the list keep their volume.</summary>
    public IReadOnlyList<double> Volumes { get; init; } = [];

    public MovieFormat Format { get; init; }

    /// <summary>Of the result in pixels, with everything around the picture. The height follows from it.</summary>
    public int? Width { get; init; }

    /// <summary>At most so many pictures in a second.</summary>
    public int? Rate { get; init; }

    /// <summary>0 to 1, for animations.</summary>
    public double Quality { get; init; } = 0.8;

    /// <summary>In bytes. The movie must not get larger than this.</summary>
    public long? LargestSize { get; init; }

    /// <summary>What is around the picture. Null leaves it as it is.</summary>
    public OutputLook? Look { get; init; }

    /// <summary>Pixels in each point of the movie, for the lengths of the look.</summary>
    public double Scale { get; init; } = 1;
}

/// <summary>Whom or what somebody hears in a sound.</summary>
public enum MovieSound
{
    /// <summary>What the computer has played.</summary>
    System,
    Microphone,
}

/// <summary>What is known of a movie.</summary>
/// <param name="Rate">Pictures in each second, on average.</param>
/// <param name="Bytes">Of the whole file.</param>
/// <param name="Sounds">In the order of its tracks.</param>
/// <param name="HasCard">Whether this computer has a graphics card. Without one, a window that plays the movie stays black.</param>
public sealed record MovieAbout(double Seconds, int Width, int Height, double Rate, long Bytes, IReadOnlyList<MovieSound> Sounds, bool HasCard = true);

/// <summary>How many small pictures of a movie somebody wants, and how many pixels each of them may have.</summary>
public readonly record struct StripSize(int Count, int Width, int Height);

/// <summary>Small pictures of a movie, evenly spread from its beginning to its end.</summary>
/// <param name="pixels">One picture after the other: 8 bit BGRA without gaps.</param>
public sealed class MovieStrip(StripSize size, byte[] pixels)
{
    public static MovieStrip None { get; } = new(default, []);

    public int Count => size.Count;

    /// <summary>Of each picture, like the height.</summary>
    public int Width => size.Width;

    public int Height => size.Height;

    public ReadOnlySpan<byte> Picture(int index)
    {
        var length = Width * Height * 4;
        return pixels.AsSpan(index * length, length);
    }

    /// <summary>The number of the picture that comes closest to a moment. 0 as well when there are none.</summary>
    /// <param name="length">Of the whole movie, in seconds.</param>
    public int Nearest(double second, double length) =>
        length > 0 ? (int)Math.Clamp(second / length * Count, 0, Math.Max(Count - 1, 0)) : 0;
}
