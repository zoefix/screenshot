namespace Screenshot.Studio.Editor;

/// <summary>The tools, in the order of the bar (windows/marks/src/tools.rs).</summary>
public static class MarkTools
{
    /// <summary>The name of the stamp, which has no key of its own.</summary>
    private const string Stamp = "stamp";

    public static IReadOnlyList<string> All { get; } =
    [
        "arrow", "rectangle", "ellipse", "pen", "highlighter", "text", "counter", "redaction", "spotlight", "magnifier", Stamp,
    ];

    /// <summary>The key of the text that names it.</summary>
    public static string Title(string tool) => $"marks.tool.{tool}";

    /// <summary>The digit that chooses it: 1 to 9, and 0 for the tenth. Null for the stamp.</summary>
    public static char? Digit(string tool)
    {
        for (var index = 0; index < All.Count; index++)
        {
            if (All[index] == tool) return tool == Stamp ? null : (char)('0' + (index + 1) % 10);
        }
        return null;
    }

    public static string? For(char digit) => All.FirstOrDefault(tool => Digit(tool) == digit);

    /// <summary>Every line that the pointer draws counts, and not only where it ends.</summary>
    public static bool IsFreehand(string? tool) => tool is "pen" or "highlighter";
}

/// <summary>The proportions that an image can be cropped to (windows/editor/src/crop.rs).</summary>
public static class CropRatios
{
    private static readonly (string Name, string Label)[] s_all =
    [
        ("free", "editor.crop.free"), ("original", "editor.crop.original"), ("square", "1:1"), ("four-three", "4:3"), ("three-two", "3:2"),
        ("wide", "16:9"), ("tall", "9:16"),
    ];

    public static IReadOnlyList<string> All { get; } = Array.ConvertAll(s_all, one => one.Name);

    /// <param name="text">The text for a key. Numbers need none.</param>
    public static string Label(string ratio, Func<string, string> text)
    {
        var label = Array.Find(s_all, one => one.Name == ratio).Label ?? ratio;
        return label.Contains(':') ? label : text(label);
    }
}

/// <summary>How closely the image can be looked at. 1 is as large as it was on the screen.</summary>
public static class EditorZoom
{
    public const double Least = 0.05;
    public const double Most = 8;

    /// <summary>How much larger or smaller the image gets with each step.</summary>
    public const double Step = 1.25;

    public static double Clamped(double zoom) => Math.Clamp(zoom, Least, Most);

    /// <summary>For a wheel, which sends 120 for each of its steps. A touchpad sends much less, and more often.</summary>
    public static double Factor(int delta) => Math.Pow(Step, Math.Clamp(delta, -960, 960) / 120.0);

    public static string Percent(double zoom) => FormattableString.Invariant($"{Math.Round(zoom * 100)}%");
}
