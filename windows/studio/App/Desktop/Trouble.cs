using System.Collections;

namespace Screenshot.Studio.Desktop;

/// <summary>What went wrong without anybody having to do something about it. For whoever starts the program from a terminal.</summary>
internal static class Trouble
{
    public static void Note(string what) => Console.Error.WriteLine($"trouble: {what}");

    /// <summary>With the way that led there, and with what the system keeps apart from the message.</summary>
    public static void Note(Exception error)
    {
        Note(error.ToString());
        foreach (DictionaryEntry detail in error.Data)
        {
            if (detail.Value is string text) Note($"{detail.Key}: {text}");
        }
    }
}
