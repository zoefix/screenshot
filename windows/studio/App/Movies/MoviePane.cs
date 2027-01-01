using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Appearance;
using Screenshot.Studio.Settings.Pages;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>
/// What becomes of a movie, at its side: the format and the size, how fast and how loud it is, and what is around it. The cards about the
/// backdrop are those of the settings.
/// </summary>
internal sealed partial class MoviePane : LookPage
{
    /// <summary>In points, as at the side of an image.</summary>
    public const double Breadth = 348;

    private const double Edge = 16;

    private readonly MovieModel _model;
    private readonly ChoiceList<MovieFormat> _formats = new(NameOf);
    private readonly ChoiceList<double> _sizes;
    private readonly ChoiceList<int?> _rates = new(rate =>
        rate is { } count ? FormattableString.Invariant($"{count}") : T("movie.rate.original"));
    private readonly ChoiceList<double> _speeds = new(speed => FormattableString.Invariant($"{speed}×"));
    private readonly ChoiceList<long?> _limits = new(limit => limit is { } bytes ? Moments.Size(bytes) : T("movie.limit.none"));
    private readonly ValueSlider _quality = new(10, 100, Percent);
    private readonly List<(SettingCard Card, ValueSlider Slider)> _volumes = [];
    private readonly SettingCard _format;
    private readonly SettingCard _qualityCard;
    private readonly SettingCard _limit;
    private readonly StackPanel _picture;
    private readonly StackPanel _look;
    private readonly Border _styles = new();
    private readonly TextBlock _note = Words(T("movie.style.note"), "NoteStyle");

    /// <summary>Those that there is a button for.</summary>
    private IReadOnlyList<OutputStyle> _offered = [];
    private ChoiceRow _row = new();
    private OutputStyle? _shown;

    /// <summary>A control changes because of the movie, so it must not change the movie in return.</summary>
    private bool _isShowing;

    public MoviePane(Desk desk, WindowFrame frame, MovieModel model)
        : base(desk, frame)
    {
        _model = model;
        Part();
        _format = Card("movie.format", "", _formats.Control);
        _formats.Chosen += _model.Choose;
        _limit = Card("movie.limit", "", _limits.Control, "movie.limit.note");
        _limits.Chosen += limit => Change(choices => choices with { Limit = limit });

        _picture = Part();
        Section("movie.picture");
        _sizes = new ChoiceList<double>(SizeText);
        Card("editor.size", "", _sizes.Control);
        _sizes.Chosen += share => Change(choices => choices with { Share = share });
        Card("record.rate", "", _rates.Control);
        _rates.Chosen += rate => Change(choices => choices with { Rate = rate });
        _qualityCard = Card("studio.style.quality", "", _quality);
        _quality.Changed += () => Change(choices => choices with { Quality = Math.Round(_quality.Value) / 100 });

        Part();
        Section("movie.playing");
        Card("movie.speed", "", _speeds.Control);
        _speeds.Chosen += speed => Change(choices => choices with { Speed = speed });
        AddSounds();

        _look = Part();
        Section("studio.pane.style");
        var styles = new FlowPanel { Spacing = 8 };
        styles.Children.Add(_styles);
        styles.Children.Add(new PresetButton(Preferences, () => ImageStyle, Choose).Control);
        Card("studio.style.style", "", styles);
        _note.Margin = new Thickness(1, 10, 0, 0);
        Add(_note);
        AddBackdrop();
        Show();
    }

    /// <summary>A sound has no picture, so there is nothing around it.</summary>
    protected override OutputStyle ImageStyle => _model.Choices.Format.IsSound() ? OutputStyle.Plain : _model.Choices.Style;

    protected override bool IsNarrow => true;

    /// <summary>Uses the height that there is.</summary>
    public void Fit(double height) => Fit(Edge, height);

    /// <summary>Shows everything as it is now, and only what there is to choose for this format.</summary>
    public void Show()
    {
        if (_model.Phase != MoviePhase.Ready) return;
        _isShowing = true;
        var (choices, format) = (_model.Choices, _model.Choices.Format);
        _formats.Show(MovieChoices.Formats(_model.HasSound), format);
        _format.Description = T($"movie.format.{MovieFormats.Names.Of(format)}");
        _limit.Visibility = Shown(format.IsMovie());
        _limits.Show(MovieChoices.Limits, choices.Limit);
        _limit.Caution = _model.IsLimitTooLow ? T("movie.failed.tooLarge") : "";

        _picture.Visibility = Shown(!format.IsSound());
        _sizes.Show(MovieChoices.Shares, choices.Share);
        _rates.Show(MovieChoices.Rates(format), choices.Rate);
        _qualityCard.Visibility = Shown(format.IsAnimation());
        _quality.Value = choices.Quality * 100;

        _speeds.Show(MovieChoices.Speeds, choices.Speed);
        foreach (var ((card, slider), volume) in _volumes.Zip(_model.Volumes))
        {
            card.Visibility = Shown(!format.IsAnimation());
            slider.Value = volume * 100;
        }

        _look.Visibility = Shown(!format.IsSound());
        ShowStyles(MovieChoices.Styles(format), choices.Style);
        _note.Visibility = Shown(ImageStyle != OutputStyle.Plain);
        if (_shown != ImageStyle)
        {
            _shown = ImageStyle;
            ShowStyle();
        }
        _isShowing = false;
    }

    /// <summary>Scrolls to the last cards.</summary>
    internal void ShowEnd()
    {
        Scroller.UpdateLayout();
        Scroller.ChangeView(null, Scroller.ScrollableHeight, null, disableAnimation: true);
    }

    private static string NameOf(MovieFormat format) =>
        format.IsSound() ? Texts.Of("movie.soundOnly", format.DisplayName()) : format.DisplayName();

    private static string Percent(int value) => Texts.Of("studio.value.percent", value);

    private string SizeText(double share)
    {
        var (width, height) = _model.SizeAt(share);
        return FormattableString.Invariant($"{width} × {height}");
    }

    private void Change(Func<MovieChoices, MovieChoices> change)
    {
        if (!_isShowing) _model.Choose(change(_model.Choices));
    }

    /// <summary>One slider for each sound that was recorded.</summary>
    private void AddSounds()
    {
        var sounds = _model.About?.Sounds ?? [];
        for (var index = 0; index < sounds.Count; index++)
        {
            var (sound, slider) = (index, new ValueSlider(0, 150, Percent));
            var name = sounds.Count == 1 ? "movie.volume"
                : sounds[index] == MovieSound.Microphone ? "record.microphone"
                : "record.systemSound";
            slider.Changed += () =>
            {
                if (!_isShowing) _model.SetVolume(sound, slider.Value);
            };
            _volumes.Add((Card(name, "", slider), slider));
        }
    }

    private void Choose(OutputStyle style)
    {
        // A look that somebody has kept may be transparent, which a movie cannot be.
        var possible = MovieChoices.Styles(_model.Choices.Format).Contains(style) ? style : OutputStyle.Backdrop;
        Change(choices => choices with { Style = possible });
    }

    /// <summary>The choices next to each other. There are others for another format.</summary>
    private void ShowStyles(IReadOnlyList<OutputStyle> offered, OutputStyle chosen)
    {
        if (!offered.SequenceEqual(_offered))
        {
            _offered = offered;
            _row = new ChoiceRow { Style = Look("SegmentTrackStyle") };
            foreach (var style in offered) _row.Add(T($"movie.style.{Choices.Styles.Of(style)}"), Look("SegmentStyle"));
            foreach (var button in _row.Buttons) (button.MinWidth, button.Padding) = (64, new Thickness(8, 4, 8, 5));
            ((INamedControl)_row).Introduce(T("studio.style.style"), "");
            _row.Chosen += index => Choose(offered[index]);
            _styles.Child = _row;
        }
        var number = offered.TakeWhile(style => style != chosen).Count();
        if (_row.Index != number) _row.Index = number;
    }
}
