namespace Screenshot.Studio.Desktop;

/// <summary>Where there is more about the app.</summary>
internal static class AppPlaces
{
    public const string Source = "https://github.com/zoefix/screenshot";
    public const string License = $"{Source}/blob/main/LICENSE";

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
