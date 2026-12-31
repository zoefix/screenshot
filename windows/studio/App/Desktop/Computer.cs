using System.Diagnostics;
using System.Runtime.InteropServices;
using Microsoft.Windows.Globalization;
using Screenshot.Studio.Wording;
using Windows.UI;
using Windows.UI.ViewManagement;

namespace Screenshot.Studio.Desktop;

/// <summary>What Windows knows about the user.</summary>
internal static unsafe class Computer
{
    private const uint ByName = 8;

    private static readonly UISettings s_system = new();

    /// <summary>Changes when the user chooses another accent color. May be raised on any thread.</summary>
    public static event Action? AccentChanged;

    static Computer() => s_system.ColorValuesChanged += (_, _) => AccentChanged?.Invoke();

    public static Color Accent => s_system.GetColorValue(UIColorType.Accent);

    /// <summary>The languages that the user prefers for windows, the best one first, such as <c>zh-TW</c>.</summary>
    public static IReadOnlyList<string> PreferredLanguages()
    {
        uint count, length = 0;
        if (!Win32.GetUserPreferredUILanguages(ByName, &count, null, &length) || length == 0) return [];
        var names = new char[length];
        fixed (char* start = names)
        {
            if (!Win32.GetUserPreferredUILanguages(ByName, &count, start, &length)) return [];
        }
        return new string(names).Split('\0', StringSplitOptions.RemoveEmptyEntries);
    }

    /// <summary>
    /// The language of what controls say by themselves, such as the names of their buttons. They ask for it once, so a change counts for
    /// them the next time the program starts.
    /// </summary>
    /// <param name="language">Such as <c>zh-TW</c>.</param>
    public static void SpeakToControls(string language)
    {
        try
        {
            ApplicationLanguages.PrimaryLanguageOverride = language;
        }
        // Then they speak the language of Windows, which is better than nothing.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    /// <summary>
    /// Libraries come from the system and from the folder of the program, never from wherever it was started. With the stricter
    /// <c>SetDefaultDllDirectories</c> the Windows App Runtime does not find its own ones.
    /// </summary>
    public static void LimitLibraries()
    {
        if (!Win32.SetDllDirectory(""))
        {
            Trouble.Note($"the folders for libraries cannot be limited, error {Marshal.GetLastPInvokeError()}");
        }
    }

    /// <summary>Opens a page or a file of the app with the program that the user has chosen for it.</summary>
    public static void Open(string place)
    {
        try
        {
            Process.Start(new ProcessStartInfo(place) { UseShellExecute = true })?.Dispose();
        }
        // There may be no such program.
        catch (Exception error) when (error is System.ComponentModel.Win32Exception or FileNotFoundException)
        {
            Trouble.Note(error);
        }
    }

    /// <summary>For when there is no window to say it in.</summary>
    public static void Alert(string title, string text)
    {
        const uint warning = 0x30, inFront = 0x10000;
        Texts.Use(Languages.Choose(Preferences.Language.System, PreferredLanguages()));
        Win32.MessageBox(0, Texts.Of(text), Texts.Of(title), warning | inFront);
    }
}
