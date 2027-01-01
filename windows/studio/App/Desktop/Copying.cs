using System.Runtime.InteropServices;
using Windows.ApplicationModel.DataTransfer;

namespace Screenshot.Studio.Desktop;

/// <summary>Puts words on the clipboard. Images get there through the program that stays open.</summary>
internal static class Copying
{
    /// <summary>Some programs look at everything that was copied, and nobody else gets to the clipboard meanwhile.</summary>
    private const int MostTries = 40;

    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(25);

    /// <returns>False when another program does not give the clipboard free.</returns>
    public static async Task<bool> Copy(string text)
    {
        var package = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        // Programs for Windows expect both signs at the end of a line.
        package.SetText(text.ReplaceLineEndings("\r\n"));
        for (var tries = 1; ; tries++)
        {
            try
            {
                Clipboard.SetContent(package);
                // It stays there when this program ends.
                Clipboard.Flush();
                return true;
            }
            catch (Exception error) when (error is COMException or UnauthorizedAccessException)
            {
                if (tries == MostTries)
                {
                    Trouble.Note(error);
                    return false;
                }
            }
            await Task.Delay(s_pause);
        }
    }
}
