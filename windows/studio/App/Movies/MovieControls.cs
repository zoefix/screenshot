using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>Below the movie: playing it, where the playhead is, how long the result gets, and the bar to cut it.</summary>
internal sealed partial class MovieControls : Compound
{
    /// <summary>All of it, in points.</summary>
    public const double Tall = Round + Gap + TrimBar.Tall;

    /// <summary>Of the button, which is a circle.</summary>
    private const double Round = 40;
    private const double Gap = 12;

    private readonly Button _play;
    private readonly FontIcon _sign = Sign("\uE768", "ToolSignStyle");
    private readonly TextBlock _time = Words("", "TimeStyle");
    private readonly TextBlock _length = Words("", "NumberStyle");
    private readonly HyperlinkButton _everything = new() { Padding = new Thickness(8, 4, 8, 5), Visibility = Visibility.Collapsed };

    private MovieModel? _model;
    private bool _isPlaying;

    public MovieControls()
    {
        _play = TextButton("", () => Wanted?.Invoke(MovieAction.Play));
        (_play.Content, _play.Padding, _play.CornerRadius) = (_sign, default, new CornerRadius(Round / 2));
        (_play.Width, _play.Height) = (Round, Round);
        _everything.Click += (_, _) => _model?.KeepEverything();
        Bar.Touched += () => Touched?.Invoke();

        var left = Row(12, _play, _time);
        var right = Row(4, _everything, _length);
        foreach (var part in new FrameworkElement[] { _time, _everything, _length }) part.VerticalAlignment = VerticalAlignment.Center;
        right.HorizontalAlignment = HorizontalAlignment.Right;
        var line = new Grid { Children = { left, right } };
        Content = Column(Gap, line, Bar);
    }

    /// <summary>Somebody has pressed the button.</summary>
    public event Action<MovieAction>? Wanted;

    /// <summary>Somebody cuts, so the movie must not go on by itself.</summary>
    public event Action? Touched;

    public TrimBar Bar { get; } = new();

    public bool CanPlay
    {
        get => _play.IsEnabled;
        set => _play.IsEnabled = value;
    }

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        _everything.Content = T("movie.keepAll");
        Bar.Speak();
        ShowPlaying(_isPlaying);
    }

    public void Open(MovieModel model)
    {
        _model = model;
        Bar.Open(model);
    }

    /// <summary>Shows everything but the playhead as it is now.</summary>
    public void Show()
    {
        if (_model is not { } model) return;
        _everything.Visibility = model.IsWhole ? Visibility.Collapsed : Visibility.Visible;
        _length.Text = Texts.Of("movie.length", MovieTimes.Text(model.Length));
        Bar.Show();
        ShowTime();
    }

    /// <summary>The playhead is somewhere else.</summary>
    public void ShowTime()
    {
        if (_model is not { } model) return;
        _time.Text = MovieTimes.Text(model.Time);
        Bar.ShowTime();
    }

    /// <summary>The button pauses a movie that plays.</summary>
    public void ShowPlaying(bool isPlaying)
    {
        _isPlaying = isPlaying;
        _sign.Glyph = isPlaying ? "\uE769" : "\uE768";
        Tips.Set(_play, T(isPlaying ? "record.pause" : "movie.play"), MovieKeys.Caption(MovieAction.Play));
    }
}
