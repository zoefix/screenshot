using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;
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

    private readonly WatermarkLine _line = new();
    private WriteableBitmap? _bitmap;
    private XamlRoot? _root;
    private OutputLook _look = new();
    private Ground _ground = Ground.None;
    private Pose _pose;

    /// <summary>Where the picture comes from while one look turns into the next.</summary>
    private (Pose Pose, Ground? Ground) _before;
    private long? _glide;

    /// <param name="name">What screen readers call it.</param>
    public StylePreview(string name)
    {
        Height = 280;
        AutomationProperties.SetName(_picture, name);
        _stage.Children.Add(_picture);
        _stage.Children.Add(_line.Words);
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
        if (look.Watermark != _look.Watermark) _line.Write(look.Watermark);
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

    private void Paint()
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

        var share = Motion.Ease(Progress());
        var pose = share < 1 ? Pose.Between(_before.Pose, _pose, share) : _pose;
        var paper = ActualTheme == ElementTheme.Dark ? Paper.OfNight : Paper.OfDay;
        var accent = Computer.Accent;
        var scene = new Scene(pose, _before.Ground ?? _ground, _ground, share, paper, new Rgb(accent.R, accent.G, accent.B));
        Bitmaps.Draw(_bitmap, density, sheet => _line.Place(_painter.Paint(scene, sheet), sheet));
    }
}
