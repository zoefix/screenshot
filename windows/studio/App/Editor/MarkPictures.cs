using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace Screenshot.Studio.Editor;

/// <summary>Makes something of <see cref="MarkIcons"/> that XAML can show, in the color of the button that it is on.</summary>
internal static class MarkPictures
{
    public static FrameworkElement Of(IReadOnlyList<IconPart> parts)
    {
        var picture = new Grid { Width = MarkIcons.Side, Height = MarkIcons.Side };
        foreach (var part in parts)
        {
            picture.Children.Add(part.Letters is { } letters ? Letters(letters, part.LetterSize) : Shape(part.Shapes, part.Opacity));
        }
        return picture;
    }

    /// <summary>How thick or how strong something is.</summary>
    /// <param name="width">In points.</param>
    public static FrameworkElement Dot(double width) => Of([MarkIcons.Dot(width)]);

    /// <summary>A few letters, which are as large on every computer as the pictures next to them.</summary>
    public static TextBlock Letters(string text, double size)
    {
        var letters = new TextBlock
        {
            Text = text, FontSize = size, FontWeight = FontWeights.SemiBold, IsTextScaleFactorEnabled = false,
            HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
            // They may be wider than the picture, and stay in its middle.
            Margin = new Thickness(-8), TextAlignment = TextAlignment.Center,
        };
        AutomationProperties.SetAccessibilityView(letters, AccessibilityView.Raw);
        return letters;
    }

    private static PathIcon Shape(IReadOnlyList<(double X, double Y)[]> shapes, double opacity)
    {
        var geometry = new PathGeometry { FillRule = FillRule.Nonzero };
        foreach (var corners in shapes) geometry.Figures.Add(Figure(corners));
        // Two specks that nobody sees: with them all parts of a picture have the same size, whatever the control makes of it.
        const double side = MarkIcons.Side, speck = 0.01;
        geometry.Figures.Add(Figure([(0, 0), (speck, 0), (0, speck)]));
        geometry.Figures.Add(Figure([(side, side), (side - speck, side), (side, side - speck)]));
        var icon = new PathIcon { Data = geometry, Opacity = opacity };
        AutomationProperties.SetAccessibilityView(icon, AccessibilityView.Raw);
        return icon;
    }

    private static PathFigure Figure((double X, double Y)[] corners)
    {
        var line = new PolyLineSegment();
        foreach (var (x, y) in corners.AsSpan(1)) line.Points.Add(new Point(x, y));
        var figure = new PathFigure { StartPoint = new Point(corners[0].X, corners[0].Y), IsClosed = true, IsFilled = true };
        figure.Segments.Add(line);
        return figure;
    }
}
