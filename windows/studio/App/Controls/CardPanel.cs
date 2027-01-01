using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Screenshot.Studio.Controls;

/// <summary>
/// Lays out a card: a sign, words, and a control at the end of the line. Where the window leaves too little room for the words, the
/// control goes below them.
/// </summary>
public sealed partial class CardPanel : Panel
{
    private const double Gap = 24;
    private const double RowGap = 12;

    /// <summary>With less than this next to the control, words would fill many short lines.</summary>
    private const double LeastWords = 180;

    private bool _isStacked;

    /// <summary>
    /// Whether there are buttons instead of words. They need all their room, and the control stays at the end of its line.
    /// </summary>
    internal bool IsFooter { get; init; }

    protected override Size MeasureOverride(Size availableSize)
    {
        if (Children is not [var sign, var words, var control]) return default;
        var endless = new Size(double.PositiveInfinity, double.PositiveInfinity);
        sign.Measure(endless);
        words.Measure(endless);
        control.Measure(endless);
        var lead = sign.DesiredSize.Width;
        var side = control.DesiredSize.Width;
        if (double.IsInfinity(availableSize.Width))
        {
            _isStacked = false;
            var width = lead + words.DesiredSize.Width + (side > 0 ? Gap + side : 0);
            return new Size(width, Math.Max(Math.Max(sign.DesiredSize.Height, words.DesiredSize.Height), control.DesiredSize.Height));
        }

        var rest = Math.Max(availableSize.Width - lead, 0);
        var beside = side > 0 ? rest - Gap - side : rest;
        _isStacked = side > 0 && beside < (IsFooter ? words.DesiredSize.Width : Math.Min(words.DesiredSize.Width, LeastWords));
        if (!_isStacked)
        {
            words.Measure(new Size(Math.Max(beside, 0), double.PositiveInfinity));
            var height = Math.Max(Math.Max(sign.DesiredSize.Height, words.DesiredSize.Height), control.DesiredSize.Height);
            return new Size(availableSize.Width, height);
        }
        words.Measure(new Size(rest, double.PositiveInfinity));
        control.Measure(new Size(rest, double.PositiveInfinity));
        return new Size(availableSize.Width, words.DesiredSize.Height + RowGap + control.DesiredSize.Height);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        if (Children is not [var sign, var words, var control]) return finalSize;
        var lead = sign.DesiredSize.Width;
        var rest = Math.Max(finalSize.Width - lead, 0);
        if (_isStacked)
        {
            var high = words.DesiredSize.Height;
            // Next to the words, because it belongs to them.
            sign.Arrange(new Rect(0, 0, lead, Math.Max(high, sign.DesiredSize.Height)));
            words.Arrange(new Rect(lead, 0, rest, high));
            var width = Math.Min(control.DesiredSize.Width, rest);
            control.Arrange(new Rect(IsFooter ? finalSize.Width - width : lead, high + RowGap, width, control.DesiredSize.Height));
            return finalSize;
        }
        var side = Math.Min(control.DesiredSize.Width, rest);
        sign.Arrange(new Rect(0, 0, lead, finalSize.Height));
        words.Arrange(new Rect(lead, 0, Math.Max(rest - (side > 0 ? side + Gap : 0), 0), finalSize.Height));
        control.Arrange(new Rect(finalSize.Width - side, 0, side, finalSize.Height));
        return finalSize;
    }
}
