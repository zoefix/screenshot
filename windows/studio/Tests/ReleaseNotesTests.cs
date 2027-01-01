using Screenshot.Studio.Notes;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same examples as the tests of the app for macOS (ReleaseNotesTests.swift).</summary>
public sealed class ReleaseNotesTests
{
    private static Block.Item Item(string text, int depth = 0, string marker = "•") => new(marker, depth, text);

    [Fact]
    public void Takes_notes_apart()
    {
        const string notes = """
            ## What’s new
            Faster than before.
            On every computer.

            - First
            - Second,
              continued
              - Nested
            1. One
            2) Two
            """;
        Check.Same<Block>(
            [
                new Block.Heading(2, "What’s new"), new Block.Paragraph("Faster than before.\nOn every computer."), Item("First"),
                Item("Second, continued"), Item("Nested", 1), Item("One", marker: "1."), Item("Two", marker: "2."),
            ],
            ReleaseNotes.Blocks(notes));
    }

    [Fact]
    public void Shows_only_the_part_in_the_right_language()
    {
        const string notes = "Intro\n## English\n- Fast\n### Fixed\n- Bug\n## 繁體中文\n- 很快\n## 日本語\n- 速い";
        Block[] english = [Item("Fast"), new Block.Heading(3, "Fixed"), Item("Bug")];
        Check.Same<Block>([Item("很快")], ReleaseNotes.Blocks(notes, "zh-Hant"));
        Check.Same<Block>([Item("速い")], ReleaseNotes.Blocks(notes, "ja"));
        Check.Same(english, ReleaseNotes.Blocks(notes, "en"));
        Check.Same(english, ReleaseNotes.Blocks(notes, "zh-Hans"));
        Assert.Equal(2, ReleaseNotes.Blocks("## New\n- One", "ja").Count);
    }

    [Theory]
    [InlineData("# C#", 1, "C#")]
    [InlineData("### Fixed ###", 3, "Fixed")]
    public void Headings_lose_their_tail(string notes, int level, string text) =>
        Check.Same<Block>([new Block.Heading(level, text)], ReleaseNotes.Blocks(notes));

    [Theory]
    [InlineData("#123 is fixed")]
    [InlineData("####### Seven")]
    public void Headings_need_a_space_and_not_too_many_signs(string notes) =>
        Check.Same<Block>([new Block.Paragraph(notes)], ReleaseNotes.Blocks(notes));

    [Fact]
    public void Code_keeps_its_lines()
    {
        const string notes = "```sh\n# not a heading\n  - not a list\n```\nAfter";
        Check.Same<Block>([new Block.Code("# not a heading\n  - not a list"), new Block.Paragraph("After")], ReleaseNotes.Blocks(notes));
        Check.Same<Block>([new Block.Code("never closed")], ReleaseNotes.Blocks("```\nnever closed"));
    }

    [Fact]
    public void Drops_pictures_comments_and_rules()
    {
        const string notes = """
            <!-- made by
            a machine -->
            Text ![shot](https://example.com/a.png)

            ---

            ![only](https://example.com/b.png)
            """;
        Check.Same<Block>([new Block.Paragraph("Text")], ReleaseNotes.Blocks(notes));
        Check.Same<Block>([new Block.Paragraph("Text")], ReleaseNotes.Blocks("Text <!-- never closed\n- hidden"));
    }

    [Fact]
    public void Reads_the_line_endings_of_Windows() =>
        Check.Same<Block>([new Block.Heading(1, "A"), Item("B")], ReleaseNotes.Blocks("# A\r\n\r\n- B\r\n"));

    [Theory]
    [InlineData("")]
    [InlineData("\n\n")]
    [InlineData("   ")]
    public void Nothing_stays_nothing(string notes) => Assert.Empty(ReleaseNotes.Blocks(notes));

    [Fact]
    public void Never_grows_without_limit()
    {
        var notes = string.Concat(Enumerable.Repeat("word ", 100_000));
        Assert.True(Assert.IsType<Block.Paragraph>(Assert.Single(ReleaseNotes.Blocks(notes))).Text.Length <= 20_000);
    }

    [Fact]
    public void Deep_lists_stay_readable() => Check.Same<Block>([Item("deep", 3)], ReleaseNotes.Blocks("                    - deep"));
}

public sealed class InlineTests
{
    [Fact]
    public void Knows_bold_text_and_code() => Check.Same(
        [
            new Piece("Bold", IsBold: true), new Piece(" and "), new Piece("co*de", IsCode: true), new Piece(" and "),
            new Piece("more", IsBold: true),
        ],
        Inline.Parse("**Bold** and `co*de` and __more__"));

    [Theory]
    [InlineData("**never closed")]
    [InlineData("`never closed")]
    [InlineData("2 * 3 * 4")]
    [InlineData("[no] (link)")]
    [InlineData("****")]
    [InlineData("snake_case_name")]
    public void Everything_else_stays_as_it_is(string text) =>
        Assert.Equal(text, string.Concat(Inline.Parse(text).Select(piece => piece.Text)));

    [Fact]
    public void A_backslash_takes_the_meaning_away() => Check.Same([new Piece("**not bold**")], Inline.Parse(@"\*\*not bold\*\*"));

    [Fact]
    public void Only_secure_links_can_be_opened()
    {
        var pieces = Inline.Parse(
            "[good](https://example.com) [plain](http://example.com) [file](file:///C:/Windows) **[both](https://a.example)**");
        Assert.Equal("good plain file both", string.Concat(pieces.Select(piece => piece.Text)));
        Check.Same(["https://example.com/", "https://a.example/"], pieces.Select(piece => piece.Link?.AbsoluteUri).OfType<string>());
        Assert.True(pieces[^1].IsBold);
    }

    [Theory]
    [InlineData("http://a.example")]
    [InlineData("javascript:alert(1)")]
    [InlineData("file:///C:/")]
    [InlineData("ms-settings:privacy")]
    [InlineData(@"\\server\share")]
    [InlineData("https://github.com@a.example/")]
    [InlineData("https:///nowhere")]
    [InlineData("nonsense")]
    [InlineData("")]
    public void Refuses_other_addresses(string address) => Assert.Null(Inline.SafeLink(address));
}

public sealed class UntrustedTests
{
    [Fact]
    public void Is_one_short_line_without_tricks()
    {
        Assert.Equal("1.2.0", Untrusted.Line(" 1.2.0\n", 32));
        Assert.Equal("gpj.exe", Untrusted.Line("\u202Egpj.exe", 32));
        Assert.Equal("a b", Untrusted.Line("a\tb", 32));
        Assert.Equal(32, Untrusted.Line(new string('9', 99), 32).Length);
    }

    [Theory]
    [InlineData("https://github.com/zoefix/screenshot/releases/tag/v1.2.0", "https://github.com/zoefix/screenshot/releases/tag/v1.2.0")]
    [InlineData("https://github.com/somebody/else/releases/tag/v1.2.0", "https://github.com/zoefix/screenshot/releases/latest")]
    [InlineData("https://github.com/zoefix/screenshot/releases/../../../somebody", "https://github.com/zoefix/screenshot/releases/latest")]
    [InlineData("http://github.com/zoefix/screenshot/releases/tag/v1.2.0", "https://github.com/zoefix/screenshot/releases/latest")]
    [InlineData("", "https://github.com/zoefix/screenshot/releases/latest")]
    public void Leads_to_a_release_of_this_app_and_nowhere_else(string address, string page) =>
        Assert.Equal(page, Untrusted.ReleasePage(address).AbsoluteUri);
}
