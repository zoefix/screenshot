using System.Text;

namespace Screenshot.Studio.Notes;

/// <summary>Some letters that look the same.</summary>
/// <param name="Link">Where they lead, if that is a place that may be opened.</param>
public readonly record struct Piece(string Text, bool IsBold = false, bool IsCode = false, Uri? Link = null);

/// <summary>Bold text, code and links within a block. Everything else stays as it was written.</summary>
public static class Inline
{
    public static List<Piece> Parse(string text)
    {
        List<Piece> pieces = [];
        Parse(text, isBold: false, link: null, pieces);
        return pieces;
    }

    /// <summary>Only secure pages can be opened. Everything else may be a program or a setting of Windows.</summary>
    public static Uri? SafeLink(string address) =>
        Uri.TryCreate(address, UriKind.Absolute, out var link) && link.Scheme == Uri.UriSchemeHttps && link.Host.Length > 0
        && link.UserInfo.Length == 0
            ? link
            : null;

    private static void Parse(string text, bool isBold, Uri? link, List<Piece> pieces)
    {
        var plain = new StringBuilder();
        var at = 0;
        while (at < text.Length)
        {
            if (text[at] == '\\' && at + 1 < text.Length && IsMark(text[at + 1]))
            {
                plain.Append(text[at + 1]);
                at += 2;
            }
            else if (text[at] == '`' && End(text, "`", at + 1) is { } code)
            {
                Flush();
                pieces.Add(new Piece(text[(at + 1)..code], isBold, IsCode: true, link));
                at = code + 1;
            }
            else if (!isBold && (Marks(text, at, "**") ?? Marks(text, at, "__")) is { } bold)
            {
                Flush();
                Parse(text[(at + 2)..bold], isBold: true, link, pieces);
                at = bold + 2;
            }
            else if (link is null && Link(text, at) is { } found)
            {
                Flush();
                Parse(found.Title, isBold, SafeLink(found.Address), pieces);
                at = found.End;
            }
            else
            {
                plain.Append(text[at++]);
            }
        }
        Flush();

        void Flush()
        {
            if (plain.Length > 0) pieces.Add(new Piece(plain.ToString(), isBold, IsCode: false, link));
            plain.Clear();
        }
    }

    /// <summary>What a backslash in front makes an ordinary character.</summary>
    private static bool IsMark(char letter) => char.IsAscii(letter) && (char.IsPunctuation(letter) || char.IsSymbol(letter));

    /// <summary>Where the marks end that begin here and have something between them.</summary>
    private static int? Marks(string text, int at, string mark) =>
        string.CompareOrdinal(text, at, mark, 0, mark.Length) == 0 && End(text, mark, at + mark.Length) is { } end ? end : null;

    private static int? End(string text, string mark, int from)
    {
        var end = from < text.Length ? text.IndexOf(mark, from, StringComparison.Ordinal) : -1;
        return end > from ? end : null;
    }

    /// <summary><c>[title](address)</c></summary>
    private static (string Title, string Address, int End)? Link(string text, int at)
    {
        if (text[at] != '[') return null;
        var middle = text.IndexOf("](", at, StringComparison.Ordinal);
        var end = middle < 0 ? -1 : text.IndexOf(')', middle);
        return middle > at + 1 && end > 0 ? (text[(at + 1)..middle], text[(middle + 2)..end].Trim(), end + 1) : null;
    }
}
