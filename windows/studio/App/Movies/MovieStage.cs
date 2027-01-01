using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Painting;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>
/// The movie the way it is going to be: only the part of the picture that is left, with everything around it that its look has. That is
/// drawn once and lies over the movie, with a hole in it. While somebody is cropping, all of the picture is there.
/// </summary>
internal sealed partial class MovieStage : Compound
{
    /// <summary>In pixels. Without this, a window that somebody resizes would need a new bitmap for every pixel.</summary>
    private const int Block = 256;

    private readonly Canvas _room = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };

    /// <summary>Everything that belongs to the result. Nothing cuts it off, whatever is beyond its edges.</summary>
    private readonly Canvas _frame = new();
    private readonly Canvas _hole = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Black) };
    private readonly RectangleGeometry _edge = new();
    private readonly Image _still = new() { Stretch = Stretch.Fill, Visibility = Visibility.Collapsed };

    /// <summary>There is not even a small picture.</summary>
    private readonly Border _blank = new()
    {
        Background = new SolidColorBrush(Microsoft.UI.Colors.Black), Visibility = Visibility.Collapsed,
        Child = new FontIcon
        {
            Glyph = "\uE8B2", FontSize = 40, Foreground = new SolidColorBrush(Microsoft.UI.Colors.White), Opacity = 0.5,
        },
    };

    private readonly Image _around = new() { Stretch = Stretch.Fill, IsHitTestVisible = false };
    private readonly Border _outline = new() { Style = Look("PictureOutlineStyle"), CornerRadius = default };
    private readonly WatermarkLine _line = new();
    private readonly CropView _crop = new();
    private readonly SurroundPainter _painter = new();

    private readonly FrameworkElement _surface;
    private readonly Func<ToStudio.About> _about;

    private MovieModel? _model;
    private View? _view;

    /// <summary>Points for each pixel of the movie.</summary>
    private double _zoom = 1;
    private WriteableBitmap? _bitmap;
    private MovieStrip _strip = MovieStrip.None;
    private WriteableBitmap?[] _stills = [];

    /// <summary>What lies behind the movie, and what that was read for.</summary>
    private (Backdrop Backdrop, Photo? Photo)? _ground;
    private Backdrop? _reading;

    /// <param name="surface">Shows the picture of the movie, and fills whatever room it gets.</param>
    /// <param name="about">Where the pictures for backdrops are.</param>
    public MovieStage(FrameworkElement surface, Func<ToStudio.About> about)
    {
        (_surface, _about) = (surface, about);
        _hole.Clip = _edge;
        foreach (var picture in new[] { surface, _still, _blank }) _hole.Children.Add(picture);
        foreach (var part in new UIElement[] { _hole, _around, _outline, _line.Words, _crop }) _frame.Children.Add(part);
        foreach (var picture in new UIElement[] { _still, _blank, _around, _outline })
        {
            AutomationProperties.SetAccessibilityView(picture, AccessibilityView.Raw);
        }
        _room.Children.Add(_frame);
        Content = _room;
        _hole.Tapped += (_, args) =>
        {
            args.Handled = true;
            Press();
        };
        _crop.Ended += applies => CropEnded?.Invoke(applies);
        SizeChanged += (_, _) => Show();
        ActualThemeChanged += (_, _) => Show();
    }

    /// <summary>Somebody wants the movie to play, or to pause.</summary>
    public event Action? Pressed;

    /// <summary>Somebody has finished cropping. Gets whether what is left counts.</summary>
    public event Action<bool>? CropEnded;

    /// <summary>Nobody would see the movie itself, so small pictures of it have to do.</summary>
    public bool ShowsStills { get; set; }

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        AutomationProperties.SetName(this, T("movie.preview"));
        _crop.Speak();
    }

    public void Open(MovieModel model) => (_model, _view) = (model, null);

    public void Press()
    {
        if (_model is { Cropping: null }) Pressed?.Invoke();
    }

    /// <summary>Shows everything as it is now.</summary>
    public void Show()
    {
        if (_model is not { About: { } about } model || XamlRoot is null || ActualWidth < 8 || ActualHeight < 8) return;
        var isCropping = model.Cropping is not null;
        var (area, look) = isCropping ? (new PixelArea(0, 0, about.Width, about.Height), null) : (model.Area, model.Look);
        var view = new View(
            area, look, GroundOf(look), isCropping, model.Scale, ActualWidth, ActualHeight, XamlRoot.RasterizationScale,
            ActualTheme == ElementTheme.Dark);
        if (view != _view)
        {
            _view = view;
            Arrange(about, view);
        }
        _crop.Show(model.Cropping, _zoom);
        ShowStill(model);
    }

    /// <summary>The playhead is somewhere else.</summary>
    public void ShowTime()
    {
        if (_model is { } model) ShowStill(model);
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new MovieStagePeer(this);

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    private void Arrange(MovieAbout about, View view)
    {
        var (density, area) = (view.Density, view.Area);
        var (width, height) = (area.Width / view.Scale, area.Height / view.Scale);
        var around = view.Look?.RoomAround(width, height, view.Scale) ?? default;
        // While somebody crops, the handles need room as well. And nothing gets larger than it was on the screen.
        var free = view.IsCropping ? 2 * CropView.Reach : 2;
        var zoom = Math.Min(
            Math.Min(
                (view.Width - free) / (width + around.Left + around.Right), (view.Height - free) / (height + around.Top + around.Bottom)),
            1);
        if (zoom <= 0) return;

        var place = view.Look is { } look ? Paint(look, width, height, around, zoom, view) : Bare(width * zoom, height * zoom, density);
        Put(_frame, Rounded((view.Width - _frame.Width) / 2), Rounded((view.Height - _frame.Height) / 2));
        Put(_hole, place.X, place.Y);
        (_hole.Width, _hole.Height) = (_blank.Width, _blank.Height) = (place.Width, place.Height);
        _edge.Rect = new Rect(0, 0, place.Width, place.Height);
        // The whole picture is there, and only a part of it shows.
        var (across, down) = (place.Width / area.Width, place.Height / area.Height);
        foreach (var picture in new[] { _surface, _still })
        {
            Put(picture, -area.Left * across, -area.Top * down);
            (picture.Width, picture.Height) = (about.Width * across, about.Height * down);
        }
        _zoom = across;
        Put(_crop, place.X - CropView.Reach, place.Y - CropView.Reach);
        (_crop.Width, _crop.Height) = (place.Width + 2 * CropView.Reach, place.Height + 2 * CropView.Reach);

        double Rounded(double points) => Math.Round(points * density) / density;
    }

    private static void Put(UIElement element, double left, double top)
    {
        Canvas.SetLeft(element, left);
        Canvas.SetTop(element, top);
    }

    /// <summary>Nothing is around the movie but a fine line, or nobody would see where a white one ends.</summary>
    /// <returns>Where the movie goes, in points of the frame.</returns>
    private Rect Bare(double width, double height, double density)
    {
        var place = new Rect(0, 0, Math.Round(width * density) / density, Math.Round(height * density) / density);
        (_frame.Width, _frame.Height) = (_outline.Width, _outline.Height) = (place.Width, place.Height);
        (_outline.Visibility, _around.Visibility) = (Shown(true), Shown(false));
        _line.Hide();
        return place;
    }

    /// <summary>Draws what is around the movie.</summary>
    /// <returns>Where the movie goes, in points of the frame.</returns>
    private Rect Paint(OutputLook look, double width, double height, Room around, double zoom, View view)
    {
        var (wide, high) = (Blocks(view.Width), Blocks(view.Height));
        // One bitmap serves as long as it can, because the garbage collector does not know how large they are.
        if (_bitmap is null || _bitmap.PixelWidth != wide || _bitmap.PixelHeight != high)
        {
            _around.Source = _bitmap = new WriteableBitmap(wide, high);
        }
        (_frame.Width, _frame.Height) = (_around.Width, _around.Height) = (wide / view.Density, high / view.Density);
        (_outline.Visibility, _around.Visibility) = (Shown(false), Shown(true));
        _line.Write(look.Watermark);

        var shadow = look.Shadow ?? new Looks.Shadow(0, 0, 0);
        var pose = new Pose(zoom, look.CornerRadiusFor(width, height), around, shadow.Sigma, shadow.OffsetY, shadow.Opacity);
        var paper = view.IsDark ? Paper.OfNight : Paper.OfDay;
        PixelArea hole = default;
        Bitmaps.Draw(_bitmap, view.Density, sheet =>
        {
            (var whole, hole) = _painter.Paint(width, height, pose, Ground.Of(look, view.Photo), paper, sheet);
            _line.Place(whole, sheet);
        });
        return new Rect(
            hole.Left / view.Density, hole.Top / view.Density, hole.Width / view.Density, hole.Height / view.Density);

        int Blocks(double points) => (int)Math.Ceiling(points * view.Density / Block) * Block;
    }

    // What lies behind the movie

    /// <summary>The picture of a backdrop, if it has one and it was read already. Until then there is a color in its place.</summary>
    private Photo? GroundOf(OutputLook? look)
    {
        if (look?.Backdrop is not { } backdrop || backdrop is Backdrop.Colors) return null;
        if (_ground is { } known && known.Backdrop == backdrop) return known.Photo;
        Read(backdrop);
        return null;
    }

    private async void Read(Backdrop backdrop)
    {
        if (_reading == backdrop) return;
        _reading = backdrop;
        // As large as the window is now. Whoever makes it much larger sees it a little softer.
        var (wide, high) = ((int)(ActualWidth * XamlRoot.RasterizationScale), (int)(ActualHeight * XamlRoot.RasterizationScale));
        var photo = PictureLoader.FileOf(backdrop, _about()) is { } file ? await PictureLoader.Load(file, wide, high) : null;
        // Somebody may have chosen another one in the meantime.
        if (_reading != backdrop) return;
        (_ground, _reading) = ((backdrop, photo), null);
        Show();
    }

    // Without somebody who plays it

    private void ShowStill(MovieModel model)
    {
        if (model.Strip != _strip) (_strip, _stills) = (model.Strip, new WriteableBitmap?[model.Strip.Count]);
        _still.Visibility = Shown(ShowsStills && _strip.Count > 0);
        _blank.Visibility = Shown(ShowsStills && _strip.Count == 0);
        if (!ShowsStills || _strip.Count == 0) return;
        var index = _strip.Nearest(model.Time, model.Seconds);
        _still.Source = _stills[index] ??= Bitmaps.Of(_strip.Picture(index).ToArray(), _strip.Width, _strip.Height);
    }

    /// <summary>Everything that the picture depends on.</summary>
    /// <param name="Area">What shows of the movie.</param>
    /// <param name="Photo">Behind it, if the look has one.</param>
    /// <param name="Scale">Pixels for each point of the movie.</param>
    /// <param name="Width">That there is room for, in points, like the height.</param>
    /// <param name="Density">Pixels for each point of the screen.</param>
    private sealed record View(
        PixelArea Area, OutputLook? Look, Photo? Photo, bool IsCropping, double Scale, double Width, double Height, double Density,
        bool IsDark);
}

/// <summary>For screen readers it is a button that plays the movie.</summary>
internal sealed partial class MovieStagePeer : FrameworkElementAutomationPeer, IInvokeProvider
{
    private readonly MovieStage _stage;

    public MovieStagePeer(MovieStage stage)
        : base(stage) => _stage = stage;

    public void Invoke() => _stage.Press();

    protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Button;

    protected override string GetClassNameCore() => nameof(MovieStage);

    protected override object? GetPatternCore(PatternInterface patternInterface) =>
        patternInterface == PatternInterface.Invoke ? this : base.GetPatternCore(patternInterface);
}
