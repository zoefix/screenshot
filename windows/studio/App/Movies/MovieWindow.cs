using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Editor;
using Screenshot.Studio.History;
using Screenshot.Studio.Shell;
using Windows.Graphics;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>
/// A movie to cut, with the bar for that right below it and everything that becomes of it at the side. This part says what is where. How a
/// movie is opened and played, and what the keys and the buttons do, is in the others.
/// </summary>
internal sealed partial class MovieWindow : Window, IStudioWindow
{
    /// <summary>In points: with less room than this the side lies over the movie, and only on request.</summary>
    private const double Roomy = 980;

    private readonly Desk _desk;
    private readonly MovieModel _model;
    private readonly IMoviePlayer _player;
    private readonly TitleBar _bar = Bar();
    private readonly Grid _root = new();
    private readonly MovieHeader _header = new();
    private readonly InfoBar _unplayable = new() { Severity = InfoBarSeverity.Informational };
    private readonly InfoBar _notice = new() { Severity = InfoBarSeverity.Error };
    private readonly Grid _body = new();

    /// <summary>The movie, and what is below it.</summary>
    private readonly Grid _desktop = new() { RowSpacing = 20 };
    private readonly MovieStage _stage;
    private readonly MovieControls _controls = new();
    private readonly CropPalette _crop = new() { VerticalAlignment = VerticalAlignment.Bottom };
    private readonly ProgressCard _progress = new();
    private readonly ProgressRing _ring = new() { Width = 40, Height = 40, Visibility = Visibility.Collapsed };
    private readonly HistoryPlaceholder _nothing = new();
    private readonly HistoryStatus _status = new() { VerticalAlignment = VerticalAlignment.Top };
    private readonly Border _side = new() { Width = MoviePane.Breadth, Padding = new Thickness(0, 12, 0, 0) };

    private MoviePane? _pane;
    private bool _showsPane = true;

    /// <summary>The side lies over the movie, which shows again as soon as somebody goes on with it.</summary>
    private bool _isAbove;
    private bool _isPeeking;

    /// <param name="movie">The path of its file.</param>
    public MovieWindow(Desk desk, string movie)
    {
        _desk = desk;
        _model = new MovieModel(
            movie, desk.Movies.Worker(), desk.Preferences, backdrop => PictureLoader.FileOf(backdrop, desk.About), Trouble.Note)
        {
            Rest = desk.Movies.Rest,
        };
        _player = desk.Movies.Player();
        _stage = new MovieStage(_player.Surface, () => desk.About);
        Fill();
        Content = _root;
        Frame = new WindowFrame(this, _root, _bar, new SizeInt32(1180, 800), new SizeInt32(760, 560), desk.Recorder);

        _stage.Open(_model);
        _controls.Open(_model);
        Connect();
        Speak();
        Begin();
    }

    public WindowFrame Frame { get; }

    internal MovieModel Model => _model;

    internal HistoryStatus Status => _status;

    /// <summary>The cards at the side.</summary>
    internal MoviePane? Side => _pane;

    // What is where

    private void Fill()
    {
        FrameworkElement[] rows = [_bar, _header, _unplayable, _notice, _body];
        foreach (var row in rows)
        {
            _root.RowDefinitions.Add(new RowDefinition { Height = row == _body ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            Grid.SetRow(row, _root.Children.Count);
            _root.Children.Add(row);
        }
        _desktop.RowDefinitions.Add(new RowDefinition());
        // As high as the controls, so that the movie stays where it is while somebody crops it.
        _desktop.RowDefinitions.Add(new RowDefinition { Height = new GridLength(MovieControls.Tall) });
        foreach (var part in new FrameworkElement[] { _stage, _controls, _crop }) _desktop.Children.Add(part);
        Grid.SetRow(_controls, 1);
        Grid.SetRow(_crop, 1);

        _body.ColumnDefinitions.Add(new ColumnDefinition());
        _body.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        FrameworkElement[] parts =
            [new Border { Style = Look("DeskStyle") }, _desktop, _ring, _nothing, _progress, _status, _side];
        foreach (var part in parts) _body.Children.Add(part);
        foreach (var part in new UIElement[] { _crop, _side }) Motion.LetAppear(part);
        _root.SizeChanged += (_, args) => Fit(args.NewSize.Width);
        _body.SizeChanged += (_, _) => _pane?.Fit(_body.ActualHeight);
    }

    private void Fit(double width)
    {
        var isAbove = width < Roomy;
        var edge = isAbove ? 16 : 28;
        _header.Margin = new Thickness(edge, 4, edge, 10);
        _header.Fit(!isAbove);
        _desktop.Margin = new Thickness(edge, 20, edge, 22);
        foreach (var line in new[] { _unplayable, _notice })
        {
            // It would keep its margins when it is closed.
            line.Margin = line.IsOpen ? new Thickness(edge, 0, edge, 8) : default;
        }
        if (isAbove != _isAbove) (_isAbove, _isPeeking) = (isAbove, false);
        _side.Style = Look(isAbove ? "AboveStyle" : "BesideStyle");
        _side.HorizontalAlignment = isAbove ? HorizontalAlignment.Right : HorizontalAlignment.Stretch;
        Grid.SetColumn(_side, isAbove ? 0 : 1);
        _side.Visibility = Shown(_pane is not null && (isAbove ? _isPeeking : _showsPane));
    }

    internal void TogglePane()
    {
        if (_isAbove) _isPeeking = !_isPeeking;
        else _showsPane = !_showsPane;
        Fit(_root.ActualWidth);
        if (_side.Visibility == Visibility.Collapsed) TakeKeyboard();
    }

    // What it says

    /// <summary>Says everything anew, in the language that it is now.</summary>
    private void Speak()
    {
        _bar.Subtitle = T("thumbnail.trim");
        _header.Speak();
        _stage.Speak();
        _controls.Speak();
        _crop.Speak();
        _progress.Speak();
        AutomationProperties.SetName(_ring, T("thumbnail.trim"));
        (_unplayable.Title, _unplayable.Message) = (T("movie.unplayable"), T("movie.unplayable.note"));
        if (_model.Phase == MoviePhase.Failed) ShowFailure();
        MakePane();
        Show();
    }

    private void MakePane()
    {
        // A page of the settings speaks only one language, so there is a new one for another.
        _pane?.Leave();
        _pane = _model.Phase == MoviePhase.Ready ? new MoviePane(_desk, Frame, _model) : null;
        _pane?.Fit(_body.ActualHeight);
        _side.Child = _pane;
        Fit(_root.ActualWidth);
    }

    private void ShowFailure() => _nothing.Show(
        "\uE7BA", "movie.failed", _model.Problem == MovieProblem.NoMedia ? "movie.failed.media" : "movie.failed.note",
        TextButton(T("action.close"), Close));

    /// <summary>Shows everything that the model knows, except for where the playhead is.</summary>
    private void Show()
    {
        Title = MovieFiles.NameOf(_model.Movie);
        var (isReady, isBusy) = (_model.Phase == MoviePhase.Ready, _model.IsMaking);
        var crop = _model.Cropping;
        _header.Show(_model);
        _desktop.Visibility = Shown(isReady);
        _desktop.IsHitTestVisible = !isBusy;
        // Somebody who crops has other buttons in the same place.
        _controls.Visibility = Shown(crop is null);
        (_controls.IsEnabled, _controls.CanPlay) = (!isBusy, !_stage.ShowsStills);
        _crop.Show(crop is null ? null : new EditorCrop(crop.Ratio, crop.Area.Width, crop.Area.Height));
        _progress.Show(_model.Progress);
        if (!isReady) return;
        _stage.Show();
        _controls.Show();
        if (_pane is not { } pane) return;
        // What somebody crops is shown without its look.
        pane.IsEnabled = crop is null && !isBusy;
        pane.Show();
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
