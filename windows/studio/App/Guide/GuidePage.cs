using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>What all steps have in common: a picture, what the step is about, and below it whatever there is to do.</summary>
internal abstract partial class GuidePage : Compound
{
    private readonly StackPanel _column = new() { MaxWidth = 640, Spacing = 24, VerticalAlignment = VerticalAlignment.Center };
    private readonly TextBlock _heading = Words("", "HeadingStyle");
    private readonly TextBlock _text = Words("", "ReadingStyle");

    /// <param name="picture">Something that shows at a glance what this is about.</param>
    protected GuidePage(Desk desk, FrameworkElement picture)
    {
        Desk = desk;
        picture.HorizontalAlignment = HorizontalAlignment.Center;
        _heading.TextAlignment = _text.TextAlignment = TextAlignment.Center;
        _text.HorizontalAlignment = _heading.HorizontalAlignment = HorizontalAlignment.Center;
        _column.Children.Add(Column(20, picture, Column(8, _heading, _text)));
        Content = new ScrollViewer { Content = _column };
    }

    protected Desk Desk { get; }

    protected string Heading
    {
        get => _heading.Text;
        set => _heading.Text = value;
    }

    protected string Text
    {
        set => _text.Text = value;
    }

    /// <summary>What a screen reader says when the page appears.</summary>
    internal string Spoken => $"{_heading.Text}. {_text.Text}";

    /// <summary>The page does not show any more.</summary>
    internal virtual void Leave()
    {
    }

    /// <summary>Uses the room that the window gives.</summary>
    /// <param name="margin">On the left and on the right.</param>
    internal virtual void Fit(double margin) => _column.Margin = new Thickness(margin, 12, margin, 24);

    protected void Add(FrameworkElement element) => _column.Children.Add(element);
}
