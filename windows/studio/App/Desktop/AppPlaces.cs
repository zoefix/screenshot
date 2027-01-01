namespace Screenshot.Studio.Desktop;

/// <summary>Where there is more about the app.</summary>
internal static class AppPlaces
{
    public const string Source = "https://github.com/zoefix/screenshot";
    public const string License = $"{Source}/blob/main/LICENSE";

    /// <summary>The program that reads pictures, beside the one that stays open.</summary>
    public static string Reader { get; } = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "screenshot-reader.exe"));

    /// <summary>The program that records and that makes other files of movies, in the same place.</summary>
    public static string Recorder { get; } = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "screenshot-recorder.exe"));

    /// <summary>The licenses of everything that others have written. The installer puts them beside the program that stays open.</summary>
    public static string Parts
    {
        get
        {
            var file = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "Licenses.txt"));
            return File.Exists(file) ? file : Source;
        }
    }
}
