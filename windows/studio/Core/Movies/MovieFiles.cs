namespace Screenshot.Studio.Movies;

/// <summary>Where new files go: next to the movie that they were made of, and never in the place of something that is there.</summary>
public static class MovieFiles
{
    /// <summary>Nobody has so many files of the same name.</summary>
    private const int Most = 9999;

    /// <summary>Something else may look at a new file at once, such as a virus scanner.</summary>
    private const int Tries = 12;
    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(120);

    /// <summary>The name of a movie without its folder and its extension.</summary>
    public static string NameOf(string movie) => Path.GetFileNameWithoutExtension(movie);

    /// <summary>
    /// A hidden folder on the same disk, in which something is made. Moving it out of there when it is finished takes no time, and until
    /// then nobody takes it for a movie.
    /// </summary>
    public static string MakeWorkshop(string movie)
    {
        var folder = Path.Combine(FolderOf(movie), $".Screenshot-{Guid.NewGuid():N}");
        Directory.CreateDirectory(folder).Attributes |= FileAttributes.Hidden;
        return folder;
    }

    public static void CloseWorkshop(string folder)
    {
        try
        {
            Directory.Delete(folder, recursive: true);
        }
        // What is left of it is hidden, and nobody misses anything.
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
        }
    }

    /// <summary>Waits until nobody has a file open any more. Whoever has played it lets go of it only after a moment.</summary>
    /// <returns>False when that takes too long.</returns>
    public static async Task<bool> IsFree(string file)
    {
        for (var tries = 1; ; tries++)
        {
            try
            {
                await using var opened = new FileStream(file, FileMode.Open, FileAccess.ReadWrite, FileShare.None);
                return true;
            }
            catch (FileNotFoundException)
            {
                return true;
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                if (tries == Tries) return false;
                await Task.Delay(s_pause);
            }
        }
    }

    /// <summary>Puts a finished file next to a movie, under the same name or the next one that is free.</summary>
    /// <returns>Where it is now.</returns>
    public static async Task<string> Place(string made, string movie)
    {
        var (folder, name, extension) = (FolderOf(movie), NameOf(movie), Path.GetExtension(made));
        for (var tries = 1; ; tries++)
        {
            // Somebody else may have taken a name since the last time.
            var target = Free(folder, name, extension, place => File.Exists(place) || Directory.Exists(place));
            try
            {
                File.Move(made, target);
                return target;
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException && tries < Tries && File.Exists(made))
            {
                await Task.Delay(s_pause);
            }
        }
    }

    /// <summary><c>Name.mp4</c>, or <c>Name 2.mp4</c> and so on where that is taken already.</summary>
    public static string Free(string folder, string name, string extension, Func<string, bool> isTaken)
    {
        for (var number = 1; number <= Most; number++)
        {
            var place = Path.Combine(folder, number == 1 ? name + extension : FormattableString.Invariant($"{name} {number}{extension}"));
            if (!isTaken(place)) return place;
        }
        return Path.Combine(folder, $"{name} {Guid.NewGuid():N}{extension}");
    }

    private static string FolderOf(string movie) =>
        Path.GetDirectoryName(movie) ?? throw new IOException("a movie is always in a folder");
}
