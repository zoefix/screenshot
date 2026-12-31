using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Notes;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;
using Block = Screenshot.Studio.Notes.Block;
using Inline = Screenshot.Studio.Notes.Inline;

namespace Screenshot.Studio.Updating;

/// <summary>What is new in a version. The text comes from the network, so nothing but letters is made of it.</summary>
internal static class NotesView
{
    private const int LongestTitle = 120;

    public static ScrollViewer Of(News news)
    {
        var column = Column(10);
        column.Margin = new Thickness(20, 16, 20, 20);
        if (Title(news) is { } title) column.Children.Add(Heading(title, "SubtitleStyle", level: 1));
        var blocks = ReleaseNotes.Blocks(news.Notes, Texts.Language);
        if (blocks.Count == 0) column.Children.Add(Words(T("studio.updates.noNotes"), "ReadingStyle"));
        foreach (var block in blocks) column.Children.Add(Element(block));
        // Without a mouse it takes the keyboard to scroll.
        var scroller = new ScrollViewer { Content = column, IsTabStop = true, UseSystemFocusVisuals = true };
        AutomationProperties.SetName(scroller, T("studio.updates.notes"));
        return scroller;
    }

    /// <summary>Many versions are simply named after their number, which the window says already.</summary>
    private static string? Title(News news)
    {
        var title = Untrusted.Line(news.Title, LongestTitle);
        string[] known = ["", news.Version, $"v{news.Version}", $"Screenshot {news.Version}"];
        return known.Contains(title) ? null : title;
    }

    private static UIElement Element(Block block)
    {
        switch (block)
        {
            case Block.Heading heading:
                return Heading(string.Concat(Inline.Parse(heading.Text).Select(piece => piece.Text)), "StrongStyle", heading.Level);
            case Block.Item item:
                var row = new Grid { ColumnSpacing = 8, Margin = new Thickness(4 + item.Depth * 20, 0, 0, 0) };
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto, MinWidth = 10 });
                row.ColumnDefinitions.Add(new ColumnDefinition());
                var marker = Words(item.Marker, "ReadingStyle");
                marker.VerticalAlignment = VerticalAlignment.Top;
                row.Children.Add(marker);
                var text = Lines(item.Text);
                Grid.SetColumn(text, 1);
                row.Children.Add(text);
                return row;
            case Block.Code code:
                var letters = Words(code.Text);
                letters.FontFamily = Monospaced();
                letters.IsTextSelectionEnabled = true;
                return new Border { Style = Look("WellStyle"), Padding = new Thickness(12, 8, 12, 8), Child = letters };
            case Block.Paragraph paragraph:
                return Lines(paragraph.Text);
            default:
                throw new ArgumentOutOfRangeException(nameof(block), block, null);
        }
    }

    private static TextBlock Heading(string text, string style, int level)
    {
        var words = Words(text, style);
        words.Margin = new Thickness(0, 6, 0, 0);
        AutomationProperties.SetHeadingLevel(words, level <= 2 ? AutomationHeadingLevel.Level2 : AutomationHeadingLevel.Level3);
        return words;
    }

    private static TextBlock Lines(string text)
    {
        var words = Words("");
        words.IsTextSelectionEnabled = true;
        foreach (var piece in Inline.Parse(text))
        {
            var run = new Run { Text = piece.Text };
            if (piece.IsBold) run.FontWeight = FontWeights.SemiBold;
            if (piece.IsCode) run.FontFamily = Monospaced();
            if (piece.Link is { } link)
            {
                var hyperlink = new Hyperlink();
                hyperlink.Inlines.Add(run);
                hyperlink.Click += (_, _) => Computer.Open(link.AbsoluteUri);
                words.Inlines.Add(hyperlink);
                // Whatever the text says, this is where it leads. Only a link that is in a text already can have a tip.
                ToolTipService.SetToolTip(hyperlink, link.AbsoluteUri);
            }
            else
            {
                words.Inlines.Add(run);
            }
        }
        return words;
    }

    private static FontFamily Monospaced() => new("Cascadia Mono, Consolas");
}
