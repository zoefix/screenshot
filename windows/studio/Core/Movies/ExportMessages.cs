namespace Screenshot.Studio.Movies;

/// <summary>What this program asks of the one that records, which can also make something else of a movie.</summary>
public abstract record ToExport
{
    private ToExport()
    {
    }

    /// <summary>The answer is <see cref="FromExport.About"/>.</summary>
    public sealed record Open(string Source, StripSize Strip) : ToExport;

    /// <summary>The answer is <see cref="FromExport.Progress"/> again and again, and then <see cref="FromExport.Done"/>.</summary>
    /// <param name="Target">Must not exist, and does not exist either when something goes wrong.</param>
    /// <param name="Picture">The file behind the movie, if its look has one.</param>
    public sealed record Export(string Source, string Target, MovieJob Job, string? Picture) : ToExport;

    /// <summary>How large the same would become. The answer is <see cref="FromExport.Estimated"/>.</summary>
    public sealed record Estimate(string Source, MovieJob Job, string? Picture) : ToExport;

    /// <summary>Nobody wants what was asked for so far. The answer to that is <see cref="MovieProblem.Nothing"/>.</summary>
    public sealed record Cancel : ToExport;
}

/// <summary>The answers.</summary>
public abstract record FromExport
{
    private FromExport()
    {
    }

    /// <param name="Strip">The size of the pictures that come right behind this message.</param>
    public sealed record About(MovieAbout Movie, StripSize Strip) : FromExport;

    /// <param name="Share">From 0 to 1.</param>
    public sealed record Progress(double Share) : FromExport;

    /// <param name="Width">In pixels, like the height. 0 for a sound.</param>
    public sealed record Done(long Bytes, int Width, int Height, double Seconds) : FromExport;

    public sealed record Estimated(long Bytes) : FromExport;

    /// <param name="Smallest">How many bytes it has at least, if it was asked to be smaller than that.</param>
    public sealed record Failed(MovieProblem Problem, long? Smallest) : FromExport;
}

/// <summary>Why nothing has come of it.</summary>
public enum MovieProblem
{
    /// <summary>This edition of Windows cannot deal with movies at all.</summary>
    NoMedia,
    NoCapture,

    /// <summary>Nothing here can write such a movie.</summary>
    NoEncoder,
    SourceGone,
    DiskFull,

    /// <summary>Somebody has changed their mind.</summary>
    Nothing,
    Other,
}
