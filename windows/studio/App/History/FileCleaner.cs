using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.History;

/// <summary>Deletes finished images that nobody has taken. The other program puts each of them into a folder of its own.</summary>
internal static class FileCleaner
{
    public static async void Delete(string file)
    {
        try
        {
            await Task.Run(() =>
            {
                File.Delete(file);
                // Only when nothing else is in it.
                if (Path.GetDirectoryName(file) is { } folder) Directory.Delete(folder);
            });
        }
        // The other program tidies up after a day.
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Trouble.Note(error);
        }
    }
}
