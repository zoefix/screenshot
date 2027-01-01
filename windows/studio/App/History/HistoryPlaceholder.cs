using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>Says why there is nothing to see, and what to do about it.</summary>
internal sealed partial class HistoryPlaceholder : Compound
{
    private readonly ScrollViewer _scroller = new() { IsTabStop = false, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };

    public HistoryPlaceholder()
    {
        Visibility = Visibility.Collapsed;
        Content = _scroller;
    }

    /// <summary>The first button, if there is one.</summary>
    public Button? First { get; private set; }

    /// <param name="title">The key of a text, like the next one.</param>
    /// <param name="buttons">What can be done about it, the most important one first.</param>
    public void Show(string glyph, string title, string note, params ReadOnlySpan<Button> buttons)
    {
        var (headline, explanation) = (Words(T(title), "SubtitleStyle"), Words(T(note), "ReadingStyle"));
        foreach (var line in new[] { headline, explanation })
        {
            line.TextAlignment = TextAlignment.Center;
            line.HorizontalAlignment = HorizontalAlignment.Center;
        }
        var column = Column(8, Sign(glyph, "LargeSignStyle"), headline, explanation);
        headline.Margin = new Thickness(0, 8, 0, 0);
        (column.MaxWidth, column.Margin) = (440, new Thickness(24));
        (column.HorizontalAlignment, column.VerticalAlignment) = (HorizontalAlignment.Center, VerticalAlignment.Center);
        First = buttons.Length > 0 ? buttons[0] : null;
        if (buttons.Length > 0)
        {
            var row = new FlowPanel { HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 12, 0, 0) };
            foreach (var button in buttons) row.Children.Add(button);
            column.Children.Add(row);
        }
        AutomationProperties.SetLiveSetting(headline, AutomationLiveSetting.Polite);
        _scroller.Content = column;
        Visibility = Visibility.Visible;
    }

    public void Hide()
    {
        Visibility = Visibility.Collapsed;
        _scroller.Content = null;
        First = null;
    }
}
