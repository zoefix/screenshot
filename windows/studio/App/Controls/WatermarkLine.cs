using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Windows.Foundation;

namespace Screenshot.Studio.Controls;

/// <summary>The line of text on a backdrop, where a finished image has it: in the middle between the image and the lower edge.</summary>
internal sealed class WatermarkLine
{
    private double _widthAtLargest;

    public WatermarkLine() => AutomationProperties.SetAccessibilityView(Words, AccessibilityView.Raw);

    /// <summary>Belongs on a canvas that begins where the drawn picture does.</summary>
    public TextBlock Words { get; } = new()
    {
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI"), FontWeight = FontWeights.Medium, FontSize = Watermark.Largest,
        TextWrapping = TextWrapping.NoWrap, TextTrimming = TextTrimming.CharacterEllipsis, IsTextScaleFactorEnabled = false,
        Opacity = 0, IsHitTestVisible = false,
    };

    /// <param name="text">Null for none.</param>
    public void Write(string? text)
    {
        if (text is null)
        {
            _widthAtLargest = 0;
            return;
        }
        Words.Text = text;
        Words.FontSize = Watermark.Largest;
        _widthAtLargest = Measured().Width;
    }

    public void Hide() => Words.Opacity = 0;

    /// <summary>In the color that is easier to read there.</summary>
    /// <param name="place">Of the finished image on the sheet.</param>
    public void Place(Placement place, Sheet sheet)
    {
        var (strip, density) = ((place.Top + place.Height - place.Edge) / place.Scale, sheet.Density);
        if (_widthAtLargest == 0 || Watermark.Size(strip) is not { } size)
        {
            Hide();
            return;
        }
        var room = Watermark.Width(place.Width / place.Scale, size);
        var zoom = place.Scale / density;
        Words.FontSize = Watermark.Fitted(size, _widthAtLargest, room) * zoom;
        var needed = Measured();
        var (width, height) = (Math.Min(needed.Width, room * zoom), needed.Height);
        // Rounded up, or the last letter could give way to dots.
        Words.Width = Math.Ceiling(width);
        Canvas.SetLeft(Words, (place.Left + place.Width / 2.0) / density - width / 2);
        Canvas.SetTop(Words, (place.Edge + (place.Top + place.Height - place.Edge) / 2.0) / density - height / 2);

        var half = (int)(width * density / 2);
        var middle = place.Left + place.Width / 2;
        var line = (int)(height * density / 4);
        var center = (place.Edge + place.Top + place.Height) / 2;
        var (left, right) = (Math.Max(middle - half, 0), Math.Min(middle + half, sheet.Width));
        var (red, green, blue) = PreviewPainter.Average(sheet, left, center - line, right, center + line);
        Words.Foreground = new SolidColorBrush(Watermark.IsWhite(red, green, blue) ? Microsoft.UI.Colors.White : Microsoft.UI.Colors.Black);
        Words.Opacity = Watermark.Opacity;
    }

    private Size Measured()
    {
        Words.Width = double.NaN;
        Words.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return Words.DesiredSize;
    }
}
