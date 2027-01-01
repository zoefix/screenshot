namespace Screenshot.Studio.Movies;

/// <summary>
/// Makes something else of movies. Everything takes a while, and can be cancelled. Whatever does not work ends with a
/// <see cref="MovieException"/>.
/// </summary>
public interface IMovieWorker : IDisposable
{
    /// <summary>What there is to know of a movie, and small pictures of it.</summary>
    /// <param name="strip">There may be none, if nothing here can show the movie.</param>
    Task<(MovieAbout About, MovieStrip Strip)> Open(string source, StripSize strip, CancellationToken token);

    /// <param name="target">Must not exist, and does not exist either when something goes wrong.</param>
    /// <param name="picture">The file behind the movie, if its look has one.</param>
    /// <param name="progress">Hears how far it has come, from 0 to 1.</param>
    Task Export(string source, string target, MovieJob job, string? picture, IProgress<double> progress, CancellationToken token);

    /// <summary>About how many bytes the same would have.</summary>
    Task<long> Estimate(string source, MovieJob job, string? picture, CancellationToken token);
}

/// <param name="smallest">How many bytes the movie has at least, if it was asked to be smaller than that.</param>
public sealed class MovieException(MovieProblem problem, long? smallest = null) : Exception($"nothing has become of a movie: {problem}")
{
    public MovieProblem Problem => problem;

    public long? Smallest => smallest;
}
