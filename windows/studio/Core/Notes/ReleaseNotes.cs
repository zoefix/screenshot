using System.Text.RegularExpressions;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Notes;

/// <summary>A part of the release notes that begins on a line of its own.</summary>
public abstract record Block
{
    private Block()
    {
    }

    public sealed record Heading(int Level, string Text) : Block;

    public sealed record Paragraph(string Text) : Block;

    /// <param name="Marker">A bullet or a number.</param>
    public sealed record Item(string Marker, int Depth, string Text) : Block;

    public sealed record Code(string Text) : Block;
}

/// <summary>
/// Takes release notes apart into what the update window shows. They come from the network, so nothing in them is loaded.
/// </summary>
public static partial class ReleaseNotes
{
    private const int Longest = 20_000;
    private const int Deepest = 3;

    /// <summary>The headings of the parts that say the same in another language.</summary>
    private static readonly Dictionary<string, string> s_languages = new()
    {
        [Languages.TraditionalChinese] = "繁體中文", [Languages.SimplifiedChinese] = "简体中文", [Languages.English] = "English",
        [Languages.Japanese] = "日本語",
    };

    /// <summary>Only the part in this language, or else the English one, when the notes have a part for each.</summary>
    public static IReadOnlyList<Block> Blocks(string markdown, string language)
    {
        var blocks = Blocks(markdown);
        var start = Start(language);
        if (start < 0) start = Start(Languages.English);
        if (start < 0) return blocks;
        var end = blocks.FindIndex(start + 1, block => block is Block.Heading heading && s_languages.ContainsValue(heading.Text));
        return blocks[(start + 1)..(end < 0 ? blocks.Count : end)];

        int Start(string wanted) => blocks.FindIndex(block => block is Block.Heading heading && heading.Text == s_languages[wanted]);
    }

    public static List<Block> Blocks(string markdown)
    {
        var reader = new Reader();
        foreach (var line in Cleaned(markdown).Split('\n')) reader.Read(line);
        return reader.Finish();
    }

    /// <summary>Without comments and pictures, and never endless.</summary>
    private static string Cleaned(string markdown)
    {
        var text = markdown.Length > Longest ? markdown[..Longest] : markdown;
        return Pictures().Replace(Comments().Replace(text.Replace("\r\n", "\n"), ""), "");
    }

    [GeneratedRegex(@"<!--.*?(-->|$)", RegexOptions.Singleline)]
    private static partial Regex Comments();

    [GeneratedRegex(@"!\[[^\]]*\]\([^)]*\)")]
    private static partial Regex Pictures();

    [GeneratedRegex(@"^(#{1,6})\s+(.+?)(\s+#+)?$")]
    private static partial Regex Headings();

    [GeneratedRegex(@"^([-*+]|[0-9]{1,3}[.)])\s+(.+)$")]
    private static partial Regex Items();

    private sealed class Reader
    {
        private readonly List<Block> _blocks = [];
        private readonly List<string> _paragraph = [];
        private Block.Item? _item;
        private List<string>? _code;

        public void Read(string line)
        {
            var text = line.Trim();
            if (_code is null && text.StartsWith('>')) text = text[1..].Trim();
            if (text.StartsWith("```", StringComparison.Ordinal))
            {
                if (_code is null) Flush();
                else _blocks.Add(new Block.Code(string.Join('\n', _code)));
                _code = _code is null ? [] : null;
            }
            else if (_code is not null)
            {
                _code.Add(line);
            }
            else if (text.Length == 0 || IsRule(text))
            {
                Flush();
            }
            else if (Headings().Match(text) is { Success: true } heading)
            {
                Flush();
                _blocks.Add(new Block.Heading(heading.Groups[1].Length, heading.Groups[2].Value));
            }
            else if (Items().Match(text) is { Success: true } item)
            {
                Flush();
                var marker = item.Groups[1].Value;
                _item = new Block.Item(char.IsAsciiDigit(marker[0]) ? $"{marker[..^1]}." : "•", Depth(line), item.Groups[2].Value);
            }
            else if (_item is not null)
            {
                _item = _item with { Text = $"{_item.Text} {text}" };
            }
            else
            {
                _paragraph.Add(text);
            }
        }

        public List<Block> Finish()
        {
            if (_code is not null) _blocks.Add(new Block.Code(string.Join('\n', _code)));
            Flush();
            return _blocks;
        }

        private void Flush()
        {
            // GitHub keeps the line breaks of a paragraph.
            if (_paragraph.Count > 0) _blocks.Add(new Block.Paragraph(string.Join('\n', _paragraph)));
            if (_item is not null) _blocks.Add(_item);
            _paragraph.Clear();
            _item = null;
        }

        private static bool IsRule(string text) =>
            text.Length >= 3 && text[0] is '-' or '*' or '_' or '=' && text.All(letter => letter == text[0]);

        private static int Depth(string line) =>
            Math.Min(line.TakeWhile(char.IsWhiteSpace).Sum(space => space == '\t' ? 4 : 1) / 2, Deepest);
    }
}
