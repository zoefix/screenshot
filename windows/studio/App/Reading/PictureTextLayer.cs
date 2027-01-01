using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;
using XamlPath = Microsoft.UI.Xaml.Shapes.Path;

namespace Screenshot.Studio.Reading;

/// <summary>
/// Lies over anything that shows a picture, and makes the text in it selectable like that of a page. Wherever there is no text, the
/// pointer gets through to what is below. What the pointer and the keys do is in the other part.
/// </summary>
internal sealed partial class PictureTextLayer : UserControl
{
    private static readonly TimeSpan s_darkening = TimeSpan.FromMilliseconds(320);
    private static readonly TimeSpan s_lightening = TimeSpan.FromMilliseconds(180);

    /// <summary>How far what is selected reaches beyond the letters, and how round it is, in points.</summary>
    private const double Overhang = 1;
    private const double Roundness = 3;

    /// <summary>Everything in it is in pixels of the picture, wherever that lies and however large it is.</summary>
    private readonly Canvas _ground = new();
    private readonly CompositeTransform _pose = new();
    private readonly XamlPath _shade = new() { Style = Look("TextShadeStyle") };
    private readonly Beam _beam = new();
    private readonly XamlPath _marker = new() { Style = Look("TextMarkerStyle") };

    /// <summary>The only thing here that the pointer can touch.</summary>
    private readonly XamlPath _reach = new() { Fill = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };

    /// <summary>The whole picture.</summary>
    private Light _image;
    private PictureWords? _words;
    private bool _isLit;
    private Storyboard? _fade;

    public PictureTextLayer()
    {
        _ground.RenderTransform = _pose;
        foreach (var part in new UIElement[] { _shade, _beam.Element, _marker, _reach }) _ground.Children.Add(part);
        Content = _ground;
        (IsTabStop, UseSystemFocusVisuals, FocusVisualMargin) = (false, true, new Thickness(-3));
        Listen();
    }

    /// <summary>The picture is being read, and somebody waits for that.</summary>
    public bool IsWaiting
    {
        get => _beam.IsShown;
        set => _beam.Show(value);
    }

    /// <summary>Everything but the text is dark. Only makes sense once there is a text.</summary>
    public bool IsLit
    {
        get => _isLit;
        set
        {
            if (_isLit == value) return;
            _isLit = value;
            if (value) ShowShade();
            Fade(value ? 1 : 0, value ? s_darkening : s_lightening);
        }
    }

    /// <summary>The shade comes or goes. A transition of the element itself would end the program if nothing was shown yet.</summary>
    private void Fade(double opacity, TimeSpan time)
    {
        _fade?.Stop();
        _fade = null;
        var from = _shade.Opacity;
        _shade.Opacity = opacity;
        if (Motion.IsCalm || !IsLoaded) return;
        var fade = new DoubleAnimation { From = from, To = opacity, Duration = time };
        Storyboard.SetTarget(fade, _shade);
        Storyboard.SetTargetProperty(fade, "Opacity");
        _fade = new Storyboard { Children = { fade } };
        _fade.Begin();
    }

    /// <summary>Something lies on the text that comes before it, such as a mark. Gets a place on this element.</summary>
    public Func<Point, bool>? IsTaken { get; set; }

    /// <summary>Brings a part of this element into view. Without it, whatever scrolls around the element does that.</summary>
    public Action<Rect>? Bring { get; set; }

    /// <summary>In the language that it is now.</summary>
    public void Speak() => AutomationProperties.SetName(this, T("access.text"));

    /// <summary>How the picture lies on this element now.</summary>
    /// <param name="width">Of the picture, in pixels, like the height.</param>
    /// <param name="place">Where all of it is on this element, and how large. It may reach beyond the element.</param>
    /// <param name="radius">Of its corners, in pixels.</param>
    public void Lie(int width, int height, Rect place, double radius = 0)
    {
        // Nobody can see it, and nothing could be found in it.
        if (width <= 0 || height <= 0 || place.Width <= 0 || place.Height <= 0) return;
        var before = _pose.ScaleX;
        (_pose.TranslateX, _pose.TranslateY) = (place.X, place.Y);
        // Not always the same: a very long picture is shown with whole pixels in both directions.
        (_pose.ScaleX, _pose.ScaleY) = (place.Width / width, place.Height / height);
        // What reaches beyond the letters is as much as before, however large they are now.
        if (before != _pose.ScaleX) ShowSelection();
        var image = new Light(new Box(0, 0, width, height), radius);
        if (_image == image) return;
        _image = image;
        (_beam.Element.Width, _beam.Element.Height) = (width, height);
        (_beam.Element.RadiusX, _beam.Element.RadiusY) = (radius, radius);
        if (_isLit) ShowShade();
    }

    /// <summary>Shows what is written in the picture. Null as long as nobody knows that.</summary>
    /// <param name="words">Has to be there for as long as it is shown.</param>
    public void Show(PictureWords? words)
    {
        if (_words == words) return;
        _words = words;
        EndDragging();
        _reach.Data = words is null ? null : Figures.Of(words.Reach.Select(area => new Light(area, 0)));
        IsTabStop = words is { Everything.Length: > 0 };
        if (_isLit) ShowShade();
        ShowSelection();
    }

    /// <summary>Nothing is selected any more.</summary>
    public void Forget()
    {
        if (_words is not { Selected.Count: > 0 } words) return;
        words.Clear();
        ShowSelection();
    }

    /// <summary>As if somebody had dragged from one pixel of the picture to another. For pictures of the windows.</summary>
    internal void Select((double X, double Y) from, (double X, double Y) to)
    {
        if (_words is not { } words) return;
        words.Press(from.X, from.Y, 0, default, extends: false);
        words.Drag(to.X, to.Y);
        Touched?.Invoke();
        ShowSelection();
    }

    /// <summary>What a screen reader reads out.</summary>
    internal string Text => _words?.Everything ?? "";

    protected override AutomationPeer OnCreateAutomationPeer() => new PictureTextLayerPeer(this);

    /// <summary>Without any text there is nothing that could stay bright.</summary>
    private void ShowShade() =>
        _shade.Data = _words is { Lights.Count: > 0 } words && _image.Area.Width > 0 ? Figures.Without(_image, words.Lights) : null;

    private void ShowSelection()
    {
        if (_words is not { Selected.Count: > 0 } words)
        {
            _marker.Data = null;
            return;
        }
        var point = 1 / Density();
        _marker.Data = Figures.Of(words.Selected.Select(area => Grown(area, Overhang * point, Roundness * point)));
    }

    private static Light Grown(Box area, double margin, double radius) => new(
        new Box(area.Left - margin, area.Top - margin, area.Width + 2 * margin, area.Height + 2 * margin), radius);

    /// <summary>How large a pixel of the picture is in the window, whatever around this element makes it larger or smaller.</summary>
    private double Density()
    {
        if (XamlRoot is null) return 1;
        var way = _ground.TransformToVisual(null);
        var width = way.TransformPoint(new(1, 0)).X - way.TransformPoint(new(0, 0)).X;
        return width > 0 ? width : 1;
    }
}
