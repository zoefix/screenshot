using System.Globalization;
using System.Text;

namespace Screenshot.Studio.Wording;

/// <summary>Puts values into texts that take some.</summary>
public static class Filling
{
    /// <summary>
    /// Fills in <c>%@</c> and <c>%d</c>, which may have a position such as <c>%2$@</c>. Chinese has a space between its characters and a
    /// foreign word, but none where one of its own takes that place.
    /// </summary>
    public static string Fill(string text, params ReadOnlySpan<object> values)
    {
        var filled = new StringBuilder(text.Length + 16);
        var next = 0;
        // Whether a value begins or ends here, apart from a space.
        var isBorder = false;
        for (var at = 0; at < text.Length; at++)
        {
            if (Placeholder(text, at) is not { } mark)
            {
                Add(text[at]);
                // Two of them stand for one.
                if (text[at] == '%' && at + 1 < text.Length && text[at + 1] == '%') at++;
                continue;
            }
            at += mark.Length - 1;
            var index = mark.Position is { } position ? position - 1 : next++;
            var value = index < values.Length ? values[index] : "";
            if (value is string word)
            {
                isBorder = true;
                foreach (var letter in word) Add(letter);
                isBorder = true;
            }
            else
            {
                filled.Append(Convert.ToString(value, CultureInfo.InvariantCulture));
                isBorder = false;
            }
        }
        return filled.ToString();

        void Add(char letter)
        {
            if (isBorder && IsIdeograph(letter) && filled.Length > 1 && filled[^1] == ' ' && IsIdeograph(filled[^2])) filled.Length--;
            filled.Append(letter);
            isBorder = isBorder && letter == ' ';
        }
    }

    private static (int Length, int? Position)? Placeholder(string text, int at)
    {
        if (text[at] != '%' || at + 1 >= text.Length) return null;
        if (text[at + 1] is '@' or 'd') return (2, null);
        return text[at + 1] is >= '1' and <= '9' && at + 3 < text.Length && text[at + 2] == '$' && text[at + 3] is '@' or 'd'
            ? (4, text[at + 1] - '0')
            : null;
    }

    /// <summary>Without the rare ones that take two units. A space more beside them does no harm.</summary>
    private static bool IsIdeograph(char letter) =>
        letter is '\u3006' or '\u3007' or >= '\u3400' and <= '\u4DBF' or >= '\u4E00' and <= '\u9FFF' or >= '\uF900' and <= '\uFAFF';
}
