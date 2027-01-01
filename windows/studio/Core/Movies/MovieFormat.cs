using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Movies;

/// <summary>What a movie can become (windows/recording/src/movie.rs).</summary>
public enum MovieFormat
{
    H264,
    Hevc,
    Gif,
    Webp,
    Apng,

    /// <summary>Only the sound, compressed.</summary>
    M4a,

    /// <summary>Only the sound, as it is.</summary>
    Wav,
}

public static class MovieFormats
{
    public static Names<MovieFormat> Names { get; } = new(
        (MovieFormat.H264, "h264"), (MovieFormat.Hevc, "hevc"), (MovieFormat.Gif, "gif"), (MovieFormat.Webp, "webp"),
        (MovieFormat.Apng, "apng"), (MovieFormat.M4a, "m4a"), (MovieFormat.Wav, "wav"));

    /// <summary>What a recording in this format is.</summary>
    public static MovieFormat Of(RecordFormat format) => format switch
    {
        RecordFormat.Hevc => MovieFormat.Hevc,
        RecordFormat.Gif => MovieFormat.Gif,
        RecordFormat.Webp => MovieFormat.Webp,
        RecordFormat.Apng => MovieFormat.Apng,
        _ => MovieFormat.H264,
    };

    public static string Extension(this MovieFormat format) => format switch
    {
        MovieFormat.H264 or MovieFormat.Hevc => "mp4",
        MovieFormat.Apng => "png",
        _ => Names.Of(format),
    };

    public static bool IsAnimation(this MovieFormat format) => format is MovieFormat.Gif or MovieFormat.Webp or MovieFormat.Apng;

    public static bool IsSound(this MovieFormat format) => format is MovieFormat.M4a or MovieFormat.Wav;

    /// <summary>It has pictures and a sound, and programs play it as a movie.</summary>
    public static bool IsMovie(this MovieFormat format) => format is MovieFormat.H264 or MovieFormat.Hevc;

    /// <summary>Whether what is around the picture may be transparent.</summary>
    public static bool HasTransparency(this MovieFormat format) => format is MovieFormat.Webp or MovieFormat.Apng;

    /// <summary>As people write it. Where there is only a sound somebody has to put that into words.</summary>
    public static string DisplayName(this MovieFormat format) => format switch
    {
        MovieFormat.H264 => "MP4 (H.264)",
        MovieFormat.Hevc => "MP4 (HEVC)",
        MovieFormat.Webp => "WebP",
        _ => Names.Of(format).ToUpperInvariant(),
    };
}
