using System.Globalization;

namespace Screenshot.Studio.Looks;

/// <summary>
/// A line of text on the backdrop, in the middle between the image and the lower edge, and never on the image itself.
/// </summary>
public static class Watermark
{
    /// <summary>In characters.</summary>
    public const int Longest = 60;

    /// <summary>Of the letters.</summary>
    public const double Opacity = 0.7;

    /// <summary>Of the font, in points.</summary>
    public const double Largest = 13;
    public const double Smallest = 7;

    /// <summary>Of the height of the strip that the text stands in.</summary>
    private const double Share = 0.36;

    private static readonly char[] s_lineEnds = ['\r', '\n', '\v', '\f', '\u0085', '\u2028', '\u2029'];

    /// <summary>One line of what the user has typed, and not too much of it. Null when nothing is left.</summary>
    public static string? Cleaned(string typed)
    {
        var line = string.Join(' ', typed.Split(s_lineEnds, StringSplitOptions.RemoveEmptyEntries)).Trim();
        return line.Length == 0 ? null : Characters.First(line, Longest);
    }

    /// <summary>Of the font in a strip of this height, both in points. Null where nobody could read it any more.</summary>
    public static double? Size(double strip)
    {
        var size = Math.Min(Largest, strip * Share);
        return size >= Smallest ? size : null;
    }

    /// <summary>How wide the line may get on a canvas of this width. On both sides there is as much air as a letter is high.</summary>
    public static double Width(double canvas, double size) => canvas - 2 * size;

    /// <summary>The size at which a line fits into its room. What does not fit even at the smallest one is cut off.</summary>
    /// <param name="size">The most there is room for in height.</param>
    /// <param name="widthAtLargest">Of the line at <see cref="Largest"/>.</param>
    public static double Fitted(double size, double widthAtLargest, double room) =>
        widthAtLargest <= 0 ? size : Math.Clamp(Largest * room / widthAtLargest, Smallest, size);

    /// <summary>White or black, whichever is easier to read on this ground. The channels go from 0 to 1.</summary>
    public static bool IsWhite(double red, double green, double blue) => Contrast(1, red, green, blue) >= Contrast(0, red, green, blue);

    /// <summary>Of letters in this shade with what is behind them, as the guidelines for accessible content count it.</summary>
    private static double Contrast(double shade, double red, double green, double blue)
    {
        var letters = Luminance(Mixed(red), Mixed(green), Mixed(blue));
        var paper = Luminance(red, green, blue);
        return (Math.Max(letters, paper) + 0.05) / (Math.Min(letters, paper) + 0.05);

        double Mixed(double channel) => channel * (1 - Opacity) + shade * Opacity;
    }

    private static double Luminance(double red, double green, double blue)
    {
        return 0.2126 * Linear(red) + 0.7152 * Linear(green) + 0.0722 * Linear(blue);

        static double Linear(double value) => value <= 0.04045 ? value / 12.92 : Math.Pow((value + 0.055) / 1.055, 2.4);
    }
}

/// <summary>Counts what people take for one character, such as a letter with its accents or an emoji.</summary>
public static class Characters
{
    public static string First(string text, int count)
    {
        var characters = StringInfo.GetTextElementEnumerator(text);
        for (var index = 0; characters.MoveNext(); index++)
        {
            if (index == count) return text[..characters.ElementIndex];
        }
        return text;
    }

    public static int Count(string text) => new StringInfo(text).LengthInTextElements;
}
