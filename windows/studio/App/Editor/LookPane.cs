using Microsoft.UI.Xaml;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Appearance;
using Screenshot.Studio.Settings.Pages;
using Screenshot.Studio.Shell;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>
/// The look of one image: the same cards as in the settings. Only the style and the size belong to the image, and everything else to all of
/// them.
/// </summary>
internal sealed partial class LookPane : LookPage
{
    /// <summary>In points. The widest row of choices fits into it in every language.</summary>
    public const double Breadth = 348;

    private const double Edge = 16;

    private readonly EditorModel _model;
    private OutputStyle? _shown;
    private ChoiceRow? _sizes;

    public LookPane(Desk desk, WindowFrame frame, EditorModel model)
        : base(desk, frame)
    {
        _model = model;
        Part();
        var styles = new ChoiceRow { Style = Look("SegmentTrackStyle") };
        foreach (var style in Choices.Styles.All) styles.Add(T(Catalogue.StyleText(style)), Look("SegmentStyle"));
        foreach (var button in styles.Buttons) (button.MinWidth, button.Padding) = (72, new Thickness(12, 4, 12, 5));
        styles.Chosen += index => _model.Choose(Choices.Styles.All[index]);
        var choices = new FlowPanel { Spacing = 8 };
        choices.Children.Add(styles);
        choices.Children.Add(new PresetButton(Preferences, () => ImageStyle, _model.Choose).Control);
        ((INamedControl)styles).Introduce(T("studio.style.style"), "");
        var card = Card("studio.style.style", "", choices);
        FollowStyle(() =>
        {
            styles.Index = Choices.Styles.All.TakeWhile(style => style != ImageStyle).Count();
            card.Description = T($"{Catalogue.StyleText(ImageStyle)}.note");
        });
        var note = Words(T("editor.look.note"), "NoteStyle");
        note.Margin = new Thickness(1, 10, 0, 0);
        Add(note);

        AddShape();
        AddBackdrop();
        AddFormat();
    }

    protected override OutputStyle ImageStyle => _model.Style;

    protected override bool IsNarrow => true;

    /// <summary>Something about the image has changed, which may be its style or its size.</summary>
    public void Show()
    {
        ShowSize();
        if (_shown == ImageStyle) return;
        _shown = ImageStyle;
        ShowStyle();
    }

    /// <summary>Uses the height that there is.</summary>
    public void Fit(double height) => Fit(Edge, height);

    /// <summary>Scrolls to the last cards.</summary>
    internal void ShowEnd()
    {
        Scroller.UpdateLayout();
        Scroller.ChangeView(null, Scroller.ScrollableHeight, null, disableAnimation: true);
    }

    protected override void AddSize()
    {
        var sizes = new ChoiceRow { Style = Look("SegmentTrackStyle") };
        foreach (var scale in EditorModel.Scales) sizes.Add(EditorZoom.Percent(scale), Look("SegmentStyle"));
        foreach (var button in sizes.Buttons) (button.MinWidth, button.Padding) = (56, new Thickness(10, 4, 10, 5));
        sizes.Chosen += index => _model.Scale = EditorModel.Scales[index];
        _sizes = sizes;
        ShowSize();
        Card("editor.size", "", sizes);
    }

    private void ShowSize()
    {
        var index = EditorModel.Scales.TakeWhile(scale => scale != _model.Scale).Count();
        if (_sizes is not null && _sizes.Index != index) _sizes.Index = index;
    }
}
