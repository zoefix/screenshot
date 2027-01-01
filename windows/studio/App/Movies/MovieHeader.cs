using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>Above the movie: what it is called, what becomes of it, and the two ways to keep that.</summary>
internal sealed partial class MovieHeader : Compound
{
    private readonly TextBlock _name = Words("", "SubtitleStyle");
    private readonly TextBlock _about = Words("", "ReadingStyle");
    private readonly Button _crop;
    private readonly Button _replace;
    private readonly Button _save;
    private readonly Button _pane;

    public MovieHeader()
    {
        // The name of a file can be as long as somebody wants it to be.
        (_name.TextWrapping, _name.TextTrimming) = (TextWrapping.NoWrap, TextTrimming.CharacterEllipsis);
        // Otherwise it would be in the middle of the room that it may take.
        _name.HorizontalAlignment = HorizontalAlignment.Left;
        _crop = Tool("\uE7A8", MovieAction.Crop);
        _replace = TextButton("", () => Wanted?.Invoke(MovieAction.Replace));
        _save = TextButton("", () => Wanted?.Invoke(MovieAction.Save), "AccentButtonStyle");
        _pane = Tool("\uE90D", MovieAction.ShowPane);
        var tools = Row(8, _crop, _replace, _save, _pane);
        tools.VerticalAlignment = VerticalAlignment.Center;
        _crop.Margin = new Thickness(0, 0, 4, 0);
        Content = Ends(Column(0, _name, _about), tools);
    }

    public event Action<MovieAction>? Wanted;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        Tips.Set(_crop, T("editor.crop"), MovieKeys.Caption(MovieAction.Crop));
        (_replace.Content, _save.Content) = (T("movie.save.replace"), T("movie.save.new"));
        Tips.Set(_save, T("movie.save.new"), MovieKeys.Caption(MovieAction.Save));
        Tips.Set(_pane, T("editor.inspector"), MovieKeys.Caption(MovieAction.ShowPane));
    }

    /// <param name="isRoomy">There is room for a long name next to the buttons.</param>
    public void Fit(bool isRoomy) => _name.MaxWidth = isRoomy ? 460 : 250;

    public void Show(MovieModel model)
    {
        _name.Text = MovieFiles.NameOf(model.Movie);
        ToolTipService.SetToolTip(_name, _name.Text);
        _about.Text = model.Phase == MoviePhase.Ready ? Described(model) : "";
        var isIdle = model is { Phase: MoviePhase.Ready, IsMaking: false, Cropping: null };
        _crop.IsEnabled = model is { Phase: MoviePhase.Ready, IsMaking: false } && !model.Choices.Format.IsSound();
        _save.IsEnabled = isIdle;
        // Nobody would find a movie again that an animation or a sound has taken the place of.
        _replace.IsEnabled = isIdle && !model.IsUnchanged && model.Choices.Format.IsMovie();
        _pane.IsEnabled = model.Phase == MoviePhase.Ready;
    }

    /// <summary>How many pixels the result has, and how large its file is going to be.</summary>
    private static string Described(MovieModel model)
    {
        var size = model.IsLimitTooLow ? "–"
            : model.Estimate is not { } bytes ? "…"
            : model.IsUnchanged ? Moments.Size(bytes)
            : $"{T("movie.about")} {Moments.Size(bytes)}";
        if (model.Choices.Format.IsSound()) return size;
        var (width, height) = model.SizeAt(model.Choices.Share);
        return FormattableString.Invariant($"{width} × {height} · {size}");
    }

    private Button Tool(string glyph, MovieAction action)
    {
        var button = SignButton(glyph, "", () => Wanted?.Invoke(action));
        button.Content = Sign(glyph, "ToolSignStyle");
        return button;
    }
}
