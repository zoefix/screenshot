using System.Text;

namespace Screenshot.Studio.Notes;

/// <summary>Makes something that can be shown of what comes from the network.</summary>
public static class Untrusted
{
    /// <summary>A single line, never longer than that, without anything that could turn the letters around it.</summary>
    /// <param name="longest">In UTF-16 units.</param>
    public static string Line(string text, int longest)
    {
        var line = new StringBuilder();
        foreach (var letter in text)
        {
            if (line.Length == longest) break;
            if (letter is '\u200E' or '\u200F' or '\u061C' or >= '\u202A' and <= '\u202E' or >= '\u2066' and <= '\u2069') continue;
            line.Append(char.IsControl(letter) || letter is '\u2028' or '\u2029' ? ' ' : letter);
        }
        return line.ToString().Trim();
    }

    /// <summary>The page of a release, if it really is one of this app. Otherwise the one that always leads to the newest.</summary>
    public static Uri ReleasePage(string address)
    {
        const string home = "https://github.com/zoefix/screenshot/releases";
        return Inline.SafeLink(address) is { } link && link.AbsoluteUri.StartsWith($"{home}/", StringComparison.OrdinalIgnoreCase)
            ? link
            : new Uri($"{home}/latest");
    }
}
