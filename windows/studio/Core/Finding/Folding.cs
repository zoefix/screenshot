using System.Text;

namespace Screenshot.Studio.Finding;

/// <summary>Makes texts alike that only differ in how they are written, so that a simple comparison finds one in the other.</summary>
public static class Folding
{
    /// <summary>Small letters without accents, and for Japanese and Latin letters only one of their widths and forms.</summary>
    public static string Fold(string text)
    {
        // Nearly everything that programs show is like this, and there is a lot of it.
        if (Ascii.IsValid(text)) return text.ToLowerInvariant();
        string parts;
        try
        {
            parts = text.Normalize(NormalizationForm.FormKD);
        }
        // Half of a character, as some keyboards type it.
        catch (ArgumentException)
        {
            return text.ToLowerInvariant();
        }
        var kept = new StringBuilder(parts.Length);
        foreach (var letter in parts)
        {
            // Accents, but not the marks that make another syllable in Japanese.
            if (letter is >= '\u0300' and <= '\u036F') continue;
            kept.Append(letter);
        }
        var folded = kept.ToString().Normalize(NormalizationForm.FormC).ToLowerInvariant();
        return string.Create(folded.Length, folded, static (letters, whole) =>
        {
            for (var index = 0; index < letters.Length; index++)
            {
                var letter = whole[index];
                // Katakana and hiragana lie in the same order.
                letters[index] = letter is >= '\u30A1' and <= '\u30F6' ? (char)(letter - 0x60) : letter;
            }
        });
    }
}
