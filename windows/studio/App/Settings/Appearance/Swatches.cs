using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Windows.Foundation;
using Windows.UI;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Appearance;

/// <summary>Small samples of what can lie behind an image.</summary>
internal static class Swatches
{
    /// <summary>In points.</summary>
    private const double Width = 36;
    private const double Height = 28;

    /// <summary>Enough pixels for screens with two of them in each point.</summary>
    private const int Density = 2;

    public static Border Of(Backdrop.Colors colors) => new() { Style = Look("SampleOutlineStyle"), Background = Gradient(colors) };

    /// <summary>One with a sign on it until there is a picture for it.</summary>
    public static Border Of(string glyph) => new() { Style = Look("SampleOutlineStyle"), Child = Sign(glyph, "SmallSignStyle") };

    public static Color ColorOf(Rgb color) => Color.FromArgb(255, color.Red, color.Green, color.Blue);

    /// <summary>What to fill a sample with, or null when nobody can read the file.</summary>
    public static async Task<Brush?> Picture(string file)
    {
        if (await PictureLoader.Load(file, (int)Width * Density, (int)Height * Density) is not { } photo) return null;
        var bitmap = new WriteableBitmap(photo.Width, photo.Height);
        photo.Pixels.CopyTo(bitmap.PixelBuffer);
        bitmap.Invalidate();
        return new ImageBrush { ImageSource = bitmap, Stretch = Stretch.UniformToFill };
    }

    /// <summary>From corner to corner, whatever the angle, as in the finished image.</summary>
    private static LinearGradientBrush Gradient(Backdrop.Colors colors)
    {
        var (down, across) = Math.SinCos(Backdrop.Colors.Angle * Math.PI / 180);
        var half = (Width * Math.Abs(across) + Height * Math.Abs(down)) / 2;
        var brush = new LinearGradientBrush
        {
            MappingMode = BrushMappingMode.Absolute,
            StartPoint = new Point(Width / 2 - across * half, Height / 2 - down * half),
            EndPoint = new Point(Width / 2 + across * half, Height / 2 + down * half),
        };
        brush.GradientStops.Add(new GradientStop { Color = ColorOf(colors.First), Offset = 0 });
        brush.GradientStops.Add(new GradientStop { Color = ColorOf(colors.Middle), Offset = Backdrop.Colors.MiddlePosition });
        brush.GradientStops.Add(new GradientStop { Color = ColorOf(colors.Last), Offset = 1 });
        return brush;
    }
}
