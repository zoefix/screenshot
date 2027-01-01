using System.Text.Json;
using Screenshot.Studio.Bridging;
using Screenshot.Studio.History;
using Screenshot.Studio.Reading;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Through the library that the windows use. What can be selected and how is tested in windows/reading.</summary>
public sealed class PictureWordsTests
{
    private static readonly Pace s_pace = new(500, 4);

    /// <summary>Two lines and a code.</summary>
    internal static PictureWords Page(bool isEmpty = false) =>
        isEmpty ? Of(hasCode: false) : Of(hasCode: true, ("The first words", 0), ("see www.example.com", 400));

    /// <param name="lines">How far down they are, in pixels. Every letter is 10 pixels wide.</param>
    internal static PictureWords Of(bool hasCode, params (string Text, int Top)[] lines) => PictureWords.Of(writer =>
    {
        writer.WriteStartObject();
        writer.WriteNumber("width", 800);
        writer.WriteNumber("height", 600);
        writer.WriteNumber("scale", 2);
        writer.WriteStartArray("lines");
        foreach (var (text, top) in lines) Line(text, top);
        writer.WriteEndArray();
        writer.WriteStartArray("codes");
        if (hasCode)
        {
            writer.WriteStartObject();
            writer.WriteString("text", "https://a.example");
            writer.WriteBoolean("isQr", true);
            Area(500, 0, 90, 90);
            writer.WriteEndObject();
        }
        writer.WriteEndArray();
        writer.WriteEndObject();

        void Line(string text, int top)
        {
            writer.WriteStartObject();
            writer.WriteString("text", text);
            writer.WriteNumber("confidence", 0.9);
            Area(0, top, text.Length * 10, 20);
            writer.WriteStartArray("letters");
            for (var letter = 0; letter < text.Length; letter++)
            {
                writer.WriteStartArray();
                writer.WriteNumberValue(letter * 10);
                writer.WriteNumberValue(letter * 10 + 10);
                writer.WriteEndArray();
            }
            writer.WriteEndArray();
            writer.WriteEndObject();
        }

        void Area(int x, int y, int width, int height)
        {
            writer.WriteStartObject("area");
            writer.WriteNumber("x", x);
            writer.WriteNumber("y", y);
            writer.WriteNumber("width", width);
            writer.WriteNumber("height", height);
            writer.WriteEndObject();
        }
    });

    [Fact]
    public void Tells_where_something_private_is()
    {
        using var words = Of(hasCode: true, ("Write to anna@example.com today", 100), ("and nothing else", 300));
        // All of the address, and two points more on each side.
        Assert.Equal(new Box(86, 96, 168, 28), Assert.Single(words.Secrets()));
        using var page = Page();
        Assert.Empty(page.Secrets());
    }

    [Fact]
    public void Knows_what_there_is()
    {
        using var words = Page();
        Assert.Equal((800, 600, true), (words.Width, words.Height, words.HasText));
        Assert.Equal("The first words\nsee www.example.com", words.Everything);
        Assert.Equal((3, 3), (words.Lights.Count, words.Reach.Count));
        Assert.Equal((Pointed.Text, Pointed.Target, Pointed.Nothing), (words.At(52, 10), words.At(510, 20), words.At(300, 200)));
        using var nothing = Page(isEmpty: true);
        Assert.Equal((false, ""), (nothing.HasText, nothing.Everything));
    }

    [Fact]
    public void The_pointer_selects()
    {
        using var words = Page();
        words.Press(41, 10, 0, s_pace, extends: false);
        Assert.Null(words.Chosen);
        words.Drag(89, 12);
        Assert.Null(words.Release(89, 12));
        Assert.Equal("first", words.Chosen);
        Assert.Equal(new Box(40, 0, 50, 20), Assert.Single(words.Selected));
        words.Press(149, 10, 9000, s_pace, extends: true);
        Assert.Equal("first words", words.Chosen);
        words.Press(52, 10, 20_000, s_pace, extends: false);
        words.Press(52, 10, 20_200, s_pace, extends: false);
        Assert.Equal("first", words.Chosen);
        words.Clear();
        Assert.Empty(words.Selected);
        Assert.Null(words.Chosen);
    }

    [Fact]
    public void A_click_leads_to_a_page()
    {
        using var words = Page();
        words.Press(100, 410, 0, s_pace, extends: false);
        Assert.Equal(new Offer("www.example.com", "www.example.com", "https://www.example.com"), words.Release(101, 410));
        Assert.Equal("https://a.example", words.Choose(510, 20)?.Text);
        Assert.Null(words.Choose(52, 10));
        Assert.Equal("first", words.Chosen);
    }

    [Fact]
    public void The_keys_go_through_it()
    {
        using var words = Page();
        List<string?> seen = [];
        while (words.Walk(isForward: true)) seen.Add(words.Chosen);
        Check.Same<string?>(["The first words", "see www.example.com", "www.example.com", "https://a.example"], seen);
        Assert.NotNull(words.Offer);
        words.SelectAll();
        Assert.Equal(words.Everything, words.Chosen);
        Assert.Null(words.Offer);
        words.Extend(isForward: false, byWord: false);
        Assert.Equal(words.Everything[..^1], words.Chosen);
    }

    [Fact]
    public void Says_why_there_is_no_text()
    {
        var (folder, program) = (Path.Combine(Path.GetTempPath(), "screenshot-no-history"), Path.Combine(Path.GetTempPath(), "nobody.exe"));
        string Problem(string root) => Assert.Throws<BridgeException>(() =>
            PictureWords.Read(root, Entries.Id(1), program, CancellationToken.None)).Problem;
        Assert.Equal(("missing", "invalid"), (Problem(folder), Problem("History")));
        var nonsense = (Action<Utf8JsonWriter>)(writer => writer.WriteNumberValue(1));
        Assert.Equal("nonsense", Assert.Throws<BridgeException>(() => PictureWords.Of(nonsense)).Problem);
    }
}
