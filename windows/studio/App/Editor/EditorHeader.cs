using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Screenshot.Studio.Controls;
using Screenshot.Studio.History;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>Above the image: what it shows, turning and cropping, how close to look, its text, and where the finished image goes.</summary>
internal sealed partial class EditorHeader : Compound
{
    private readonly TextBlock _name = Words("", "SubtitleStyle");
    private readonly TextBlock _about = Words("", "ReadingStyle");
    private readonly StackPanel _shape = Row(2);
    private readonly StackPanel _ways = Row(2);
    private readonly TextBlock _zoom = Words("", "NumberStyle");
    private readonly MenuFlyout _menu = new() { Placement = FlyoutPlacementMode.BottomEdgeAlignedRight };
    private readonly DropDownButton _closeness;
    private readonly Button _look;
    private readonly Button _copy;
    private Button? _read;
    private bool _isReading;

    /// <summary>Those that do something with a whole image. Whoever crops first says what is left.</summary>
    private readonly List<Button> _buttons = [];

    public EditorHeader()
    {
        (_zoom.MinWidth, _zoom.TextAlignment) = (42, TextAlignment.Center);
        _closeness = new DropDownButton { Content = _zoom, Flyout = _menu, IsEnabled = false };
        _look = Sign("\uE90D", EditorAction.ShowLook);
        _copy = TextButton("", () => Perform(EditorAction.Copy), "AccentButtonStyle");
        (_copy.Padding, _copy.Margin) = (new Thickness(12, 6, 14, 6), new Thickness(8, 0, 8, 0));
        var tools = Row(12, _shape, _closeness, _ways);
        tools.VerticalAlignment = VerticalAlignment.Center;
        Content = Ends(Column(0, _name, _about), tools);
    }

    /// <summary>Somebody wants to do something with the image, or to look closer.</summary>
    public event Action<EditorCommand>? Wanted;

    /// <summary>Somebody wants to see the image in this size.</summary>
    public event Action<double>? ZoomWanted;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        _buttons.Clear();
        _shape.Children.Clear();
        _shape.Children.Add(Tool("\uE7A8", "editor.crop", EditorAction.Crop));
        _shape.Children.Add(Tool("\uE7AD", "editor.rotate", EditorAction.Rotate));
        var flip = Tool("", "editor.flip", EditorAction.Flip);
        flip.Content = MarkPictures.Of(MarkIcons.Symbol("flip"));
        _shape.Children.Add(flip);

        _ways.Children.Clear();
        _read = Tool(CaptureButtons.Glyph(HistoryAction.Read), HistoryAction.Read.Title(), EditorAction.Read);
        ShowReading(_isReading);
        _ways.Children.Add(_read);
        _ways.Children.Add(
            Tool(CaptureButtons.Glyph(HistoryAction.Translate), HistoryAction.Translate.Title(), EditorAction.Translate));
        _ways.Children.Add(Tool("\uE718", "selection.pin", EditorAction.Pin));
        _ways.Children.Add(Tool("\uE72D", "editor.share", EditorAction.Share));
        _ways.Children.Add(Tool("\uE74E", "action.save", EditorAction.Save));
        _copy.Content = Row(8, Parts.Sign("\uE8C8", "ToolSignStyle"), new TextBlock { Text = T("action.copy") });
        Tips.Set(_copy, T("action.copy"), EditorAction.Copy);
        _buttons.Add(_copy);
        _ways.Children.Add(_copy);
        Tips.Set(_look, T("editor.inspector"), EditorAction.ShowLook);
        _ways.Children.Add(_look);

        AutomationProperties.SetName(_closeness, T("editor.zoom"));
        ToolTipService.SetToolTip(_closeness, T("editor.zoom"));
        _menu.Items.Clear();
        _menu.Items.Add(Item(T("editor.zoom.fit"), EditorAction.Fit));
        _menu.Items.Add(Item("100%", EditorAction.Actual));
        var twice = new MenuFlyoutItem { Text = "200%" };
        twice.Click += (_, _) => ZoomWanted?.Invoke(2);
        _menu.Items.Add(twice);
        _menu.Items.Add(new MenuFlyoutSeparator());
        _menu.Items.Add(Item(T("editor.zoom.in"), EditorAction.ZoomIn));
        _menu.Items.Add(Item(T("editor.zoom.out"), EditorAction.ZoomOut));
    }

    /// <param name="about">How large the image is, and when it was captured.</param>
    public void Introduce(string name, string about) => (_name.Text, _about.Text) = (name, about);

    /// <param name="state">Null as long as there is no image.</param>
    public void Show(EditorState? state)
    {
        foreach (var button in _buttons) button.IsEnabled = state is { Crop: null };
        _look.IsEnabled = _closeness.IsEnabled = state is not null;
        _zoom.Text = state is null ? "" : EditorZoom.Percent(state.Zoom);
        AutomationProperties.SetItemStatus(_closeness, _zoom.Text);
    }

    /// <summary>The tool that lights up the text is on.</summary>
    public void ShowReading(bool isOn)
    {
        _isReading = isOn;
        if (_read is null) return;
        _read.Style = Look(isOn ? "AccentButtonStyle" : "SubtleButtonStyle");
        var name = T(HistoryAction.Read.Title());
        AutomationProperties.SetName(_read, isOn ? Texts.Of("access.on", name) : name);
    }

    private void Perform(EditorAction action) => Wanted?.Invoke(new EditorCommand(action));

    private Button Tool(string glyph, string name, EditorAction action)
    {
        var button = Sign(glyph, action);
        Tips.Set(button, T(name), action);
        _buttons.Add(button);
        return button;
    }

    private Button Sign(string glyph, EditorAction action)
    {
        var button = SignButton(glyph, "", () => Perform(action));
        button.Content = Parts.Sign(glyph, "ToolSignStyle");
        return button;
    }

    private MenuFlyoutItem Item(string name, EditorAction action)
    {
        var item = new MenuFlyoutItem { Text = name, KeyboardAcceleratorTextOverride = EditorKeys.Caption(action) ?? "" };
        item.Click += (_, _) => Perform(action);
        return item;
    }
}
