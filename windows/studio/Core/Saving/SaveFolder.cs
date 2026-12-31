namespace Screenshot.Studio.Saving;

/// <summary>The folder that screenshots are saved in, as the settings describe it.</summary>
/// <param name="stored">Empty for the usual one.</param>
/// <param name="usual">Which the other program knows.</param>
public sealed class SaveFolder(string stored, string usual)
{
    public bool IsUsual => stored.Length == 0;

    public string Path => IsUsual ? usual : stored;

    /// <summary>The usual folder appears with the first screenshot. Any other one has to be there.</summary>
    public bool IsMissing => !IsUsual && !Directory.Exists(stored);

    /// <summary>What to store for a folder that the user has picked, or null when nothing can be saved in it.</summary>
    public string? Stored(string picked)
    {
        var folder = System.IO.Path.TrimEndingDirectorySeparator(System.IO.Path.GetFullPath(picked));
        if (!CanWrite(folder)) return null;
        return string.Equals(folder, System.IO.Path.TrimEndingDirectorySeparator(usual), StringComparison.OrdinalIgnoreCase) ? "" : folder;
    }

    /// <summary>Whether a file can be made there. Only trying tells, because rights come from many places.</summary>
    private static bool CanWrite(string folder)
    {
        try
        {
            var file = System.IO.Path.Combine(folder, System.IO.Path.GetRandomFileName());
            using (new FileStream(file, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1, FileOptions.DeleteOnClose))
            {
                return true;
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            return false;
        }
    }
}
