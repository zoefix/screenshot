using System.Diagnostics;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Controls;

/// <summary>What the current look makes of a small sample, drawn with the numbers that a finished image gets.</summary>
internal sealed partial class StylePreview : Compound
{
    private const double Inset = 12;

    /// <summary>Of the sample, which is the widest thing that ever shows: with less around it, or with a wider shape.</summary>
    private const double WidestShape = 16.0 / 9;

    private static readonly TimeSpan s_glide = TimeSpan.FromMilliseconds(260);

    private readonly PreviewPainter _painter = new();
    private readonly Image _picture = new() { Stretch = Stretch.Fill };
    private readonly Canvas _stage = new()
    {
        HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
    };

    private readonly TextBlock _line = new()
    {
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI"), FontWeight = FontWeights.Medium, FontSize = Watermark.Largest,
        TextWrapping = TextWrapping.NoWrap, TextTrimming = TextTrimming.CharacterEllipsis, IsTextScaleFactorEnabled = false,
        Opacity = 0,
    };

    private WriteableBitmap? _bitmap;
    private XamlRoot? _root;
    private OutputLook _look = new();
    private Ground _ground = Ground.None;
    private Pose _pose;

    /// <summary>Where the picture comes from while one look turns into the next.</summary>
    private (Pose Pose, Ground? Ground) _before;
    private long? _glide;
    private double _widthAtLargest;

    /// <param name="name">What screen readers call it.</param>
    public StylePreview(string name)
    {
        Height = 280;
        AutomationProperties.SetAccessibilityView(_line, AccessibilityView.Raw);
        AutomationProperties.SetName(_picture, name);
        _stage.Children.Add(_picture);
        _stage.Children.Add(_line);
        Content = new Border { Style = Look("WellStyle"), Child = _stage };
        Loaded += OnLoaded;
        Unloaded += OnUnloaded;
        SizeChanged += (_, _) => Settle();
        ActualThemeChanged += (_, _) => Paint();
    }

    /// <summary>In pixels: as much as a picture behind the sample has to cover.</summary>
    internal (int Width, int Height) MostPixels
    {
        get
        {
            var density = _root?.RasterizationScale ?? 1;
            var height = Math.Max((Height - 2 * Inset) * density, 1);
            return ((int)Math.Ceiling(height * WidestShape), (int)Math.Ceiling(height));
        }
    }

    /// <summary>Shows another look.</summary>
    /// <param name="photo">What was loaded for its backdrop, if that is a picture.</param>
    /// <param name="glides">False while somebody drags a slider, which the picture must not lag behind.</param>
    internal void Show(OutputLook look, Photo? photo, bool glides)
    {
        if (look.Watermark != _look.Watermark) Write(look.Watermark);
        var before = Current();
        _look = look;
        _ground = Ground.Of(look, photo);
        _pose = Fitted();
        if (glides && _root is not null && !Motion.IsCalm && _pose.Zoom > 0 && before.Pose.Zoom > 0)
        {
            _before = before;
            if (_glide is null) CompositionTarget.Rendering += OnRendering;
            _glide = Stopwatch.GetTimestamp();
        }
        else
        {
            StopGliding();
        }
        Paint();
    }

    private void OnLoaded(object sender, RoutedEventArgs args)
    {
        if (_root is not null) return;
        _root = XamlRoot;
        _root.Changed += OnRootChanged;
        Computer.AccentChanged += OnAccentChanged;
        Settle();
    }

    private void OnUnloaded(object sender, RoutedEventArgs args)
    {
        // It has only moved to another place.
        if (IsLoaded) return;
        StopGliding();
        Computer.AccentChanged -= OnAccentChanged;
        if (_root is not null) _root.Changed -= OnRootChanged;
        _root = null;
    }

    private void OnRootChanged(XamlRoot sender, XamlRootChangedEventArgs args)
    {
        if (_bitmap is not null && _bitmap.PixelHeight != MostPixels.Height) Settle();
    }

    private void OnAccentChanged() => DispatcherQueue.TryEnqueue(Paint);

    private void OnRendering(object? sender, object args)
    {
        if (Progress() >= 1) StopGliding();
        Paint();
    }

    private void StopGliding()
    {
        if (_glide is null) return;
        _glide = null;
        CompositionTarget.Rendering -= OnRendering;
    }

    private double Progress() => _glide is { } start ? Stopwatch.GetElapsedTime(start) / s_glide : 1;

    /// <summary>What shows right now, which may be halfway between two looks.</summary>
    private (Pose Pose, Ground Ground) Current() =>
        Progress() is < 1 and var share ? (Pose.Between(_before.Pose, _pose, Motion.Ease(share)), _ground) : (_pose, _ground);

    /// <summary>The room has another size, or the pixels have.</summary>
    private void Settle()
    {
        StopGliding();
        _pose = Fitted();
        Paint();
    }

    private Pose Fitted()
    {
        var density = _root?.RasterizationScale ?? 1;
        var (width, height) = MostPixels;
        // Lengths are rounded to pixels one by one, so a little stays free.
        var wide = Math.Min((width - 2) / density, ActualWidth - 2 * Inset);
        return wide > 0 && height > 2 ? Pose.Of(_look, wide, (height - 2) / density) : default;
    }

    private unsafe void Paint()
    {
        if (_root is null || _pose.Zoom <= 0) return;
        var density = _root.RasterizationScale;
        var (width, height) = MostPixels;
        // One bitmap serves every look, because the garbage collector does not know how large they are.
        if (_bitmap is null || _bitmap.PixelWidth != width || _bitmap.PixelHeight != height)
        {
            _picture.Source = _bitmap = new WriteableBitmap(width, height);
        }
        (_stage.Width, _stage.Height) = (_picture.Width, _picture.Height) = (width / density, height / density);

        var buffer = _bitmap.PixelBuffer;
        if (!WindowsRuntimeMarshal.TryGetDataUnsafe(buffer, out var pixels))
        {
            throw new InvalidOperationException("The pixels of the preview are out of reach.");
        }
        var share = Motion.Ease(Progress());
        var pose = share < 1 ? Pose.Between(_before.Pose, _pose, share) : _pose;
        var paper = ActualTheme == ElementTheme.Dark ? Paper.OfNight : Paper.OfDay;
        var accent = Computer.Accent;
        var sheet = new Sheet((byte*)pixels, width, height, density);
        var scene = new Scene(pose, _before.Ground ?? _ground, _ground, share, paper, new Rgb(accent.R, accent.G, accent.B));
        var place = _painter.Paint(scene, sheet);
        PlaceLine(place, sheet, density);
        GC.KeepAlive(buffer);
        _bitmap.Invalidate();
    }

    // The line of text on the backdrop

    private void Write(string? text)
    {
        if (text is null)
        {
            _widthAtLargest = 0;
            return;
        }
        _line.Text = text;
        _line.FontSize = Watermark.Largest;
        _line.Width = double.NaN;
        _line.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        _widthAtLargest = _line.DesiredSize.Width;
    }

    /// <summary>In the middle between the image and the lower edge, in the color that is easier to read there.</summary>
    private void PlaceLine(Placement place, Sheet sheet, double density)
    {
        var strip = (place.Top + place.Height - place.Edge) / place.Scale;
        if (_widthAtLargest == 0 || Watermark.Size(strip) is not { } size)
        {
            _line.Opacity = 0;
            return;
        }
        var room = Watermark.Width(place.Width / place.Scale, size);
        var zoom = place.Scale / density;
        _line.FontSize = Watermark.Fitted(size, _widthAtLargest, room) * zoom;
        _line.Width = double.NaN;
        _line.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var (width, height) = (Math.Min(_line.DesiredSize.Width, room * zoom), _line.DesiredSize.Height);
        // Rounded up, or the last letter could give way to dots.
        _line.Width = Math.Ceiling(width);
        Canvas.SetLeft(_line, (place.Left + place.Width / 2.0) / density - width / 2);
        Canvas.SetTop(_line, (place.Edge + (place.Top + place.Height - place.Edge) / 2.0) / density - height / 2);

        var half = (int)(width * density / 2);
        var middle = place.Left + place.Width / 2;
        var line = (int)(height * density / 4);
        var center = (place.Edge + place.Top + place.Height) / 2;
        var (left, right) = (Math.Max(middle - half, 0), Math.Min(middle + half, sheet.Width));
        var (red, green, blue) = PreviewPainter.Average(sheet, left, center - line, right, center + line);
        _line.Foreground = new SolidColorBrush(Watermark.IsWhite(red, green, blue) ? Microsoft.UI.Colors.White : Microsoft.UI.Colors.Black);
        _line.Opacity = Watermark.Opacity;
    }
}
