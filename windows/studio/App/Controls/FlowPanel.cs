using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Screenshot.Studio.Controls;

/// <summary>Things in a row, and in as many rows as it takes.</summary>
public sealed partial class FlowPanel : Panel
{
    /// <summary>Between things next to each other, and between rows.</summary>
    public double Spacing { get; set; } = 8;

    protected override Size MeasureOverride(Size availableSize) => Place(availableSize.Width, isFinal: false);

    protected override Size ArrangeOverride(Size finalSize)
    {
        Place(finalSize.Width, isFinal: true);
        return finalSize;
    }

    private Size Place(double most, bool isFinal)
    {
        double left = 0, top = 0, row = 0, widest = 0;
        foreach (var child in Children)
        {
            if (!isFinal) child.Measure(new Size(most, double.PositiveInfinity));
            var size = child.DesiredSize;
            // Collapsed.
            if (size.Width == 0) continue;
            if (left > 0 && left + size.Width > most + 0.5)
            {
                top += row + Spacing;
                (left, row) = (0, 0);
            }
            if (isFinal) child.Arrange(new Rect(left, top, size.Width, size.Height));
            left += size.Width + Spacing;
            row = Math.Max(row, size.Height);
            widest = Math.Max(widest, left - Spacing);
        }
        return new Size(widest, top + row);
    }
}
