using System.Globalization;
using System.Text;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Saving;

/// <summary>How the name of a screenshot is put together. The settings leave the usual template empty.</summary>
public static class FileNameTemplate
{
    private const int Longest = 200;

    /// <summary>The parts that people can insert. Others work as well (core/screenshot-store/src/file_name.rs).</summary>
    public static IReadOnlyList<string> Tokens { get; } = ["date", "time", "app", "width", "height"];

    public static string Shown(string stored, string standard) => stored.Length == 0 ? standard : stored;

    public static string Stored(string typed, string standard)
    {
        var text = typed.Trim();
        if (text.Length > Longest) text = text[..Longest];
        return text == standard ? "" : text;
    }

    /// <summary>The name that a screenshot taken at that moment would get.</summary>
    public static string Example(string template, DateTime moment, string app, ImageFormat format)
    {
        var values = new Dictionary<string, string>
        {
            ["date"] = moment.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            ["time"] = moment.ToString("HH.mm.ss", CultureInfo.InvariantCulture),
            ["app"] = app, ["window"] = "", ["width"] = "1280", ["height"] = "720", ["number"] = "1",
        };
        return $"{FileName.Render(template, values)}.{format.Extension()}";
    }
}

/// <summary>The rules of the core for names, which the other program follows. Here they are only for the example.</summary>
internal static class FileName
{
    private const int MostBytes = 200;
    private const string Fallback = "Screenshot";
    private const string Separators = "-_.,:;|/\\·–—、，";
    private const string Refused = "/\\:*?\"<>|";

    public static string Render(string template, IReadOnlyDictionary<string, string> values)
    {
        var name = new StringBuilder();
        foreach (var letter in Fill(template, values))
        {
            if (letter is '\u200E' or '\u200F' or >= '\u202A' and <= '\u202E' or >= '\u2066' and <= '\u2069') continue;
            name.Append(Refused.Contains(letter) ? '-' : char.IsControl(letter) || letter is '\u2028' or '\u2029' ? ' ' : letter);
        }
        var trimmed = WithoutDevice(Trimmed(name.ToString()));
        while (Encoding.UTF8.GetByteCount(trimmed) > MostBytes) trimmed = trimmed[..^(char.IsLowSurrogate(trimmed[^1]) ? 2 : 1)];
        trimmed = Trimmed(trimmed);
        return trimmed.Length == 0 ? Fallback : trimmed;
    }

    /// <summary>
    /// Unknown tokens stay as they are. One without a value takes the separator before it along, or the one after it if there is none
    /// before.
    /// </summary>
    private static string Fill(string template, IReadOnlyDictionary<string, string> values)
    {
        var name = new StringBuilder();
        // Everything from here on was typed into the template and is no part of a value.
        var typed = 0;
        var skips = false;
        var at = 0;
        while (at < template.Length)
        {
            var end = template[at] == '{' ? template.IndexOf('}', at) : -1;
            if (end > 0 && values.TryGetValue(template[(at + 1)..end], out var value))
            {
                at = end + 1;
                if (!string.IsNullOrWhiteSpace(value))
                {
                    name.Append(value);
                    (typed, skips) = (name.Length, false);
                    continue;
                }
                var before = name.Length;
                while (name.Length > typed && IsSeparator(name[^1])) name.Length--;
                skips = name.Length == before;
                continue;
            }
            var letter = template[at++];
            if (skips && IsSeparator(letter)) continue;
            skips = false;
            name.Append(letter);
        }
        return name.ToString();
    }

    /// <summary>Windows reserves some names for devices, whatever extension follows.</summary>
    private static string WithoutDevice(string name)
    {
        var stem = name.Split('.')[0].TrimEnd();
        var device = stem.ToUpperInvariant();
        var isPort = device.Length == 4 && device[..3] is "COM" or "LPT" && "0123456789¹²³".Contains(device[3]);
        var isReserved = isPort || device is "CON" or "PRN" or "AUX" or "NUL" or "CONIN$" or "CONOUT$";
        return isReserved ? $"{stem}_{name[stem.Length..]}" : name;
    }

    private static bool IsSeparator(char letter) => char.IsWhiteSpace(letter) || Separators.Contains(letter);

    private static string Trimmed(string name)
    {
        var (start, end) = (0, name.Length);
        while (start < end && IsEdge(name[start])) start++;
        while (end > start && IsEdge(name[end - 1])) end--;
        return name[start..end];
    }

    private static bool IsEdge(char letter) => letter == '.' || char.IsWhiteSpace(letter);
}
