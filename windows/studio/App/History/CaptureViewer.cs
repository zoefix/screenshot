using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Wording;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>
/// One capture, as large as the window allows. It can be looked at closer, a long one scrolls, and the arrow keys lead to the next. First
/// it shows the small picture that is there already, and then a finished one that is as sharp as the screen. Where the picture comes from
/// and what the mouse and the keys do is in the other parts.
/// </summary>
internal sealed partial class CaptureViewer : Compound
{
    private readonly Desk _desk;
    private readonly FinishedFiles _finished;
    private readonly TextBlock _name = Words("", "SubtitleStyle");
    private readonly TextBlock _about = Words("", "ReadingStyle");
    private readonly StackPanel _tools = Row(2);
    private readonly Grid _stage = new();
    private readonly Grid _page = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
    private readonly Grid _frame = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    private readonly Image _picture = new() { Stretch = Stretch.Fill };
    private readonly Border _outline = new() { Style = Look("PictureOutlineStyle") };
    private readonly ScrollViewer _scroller;
    private readonly ProgressRing _ring = new() { Width = 40, Height = 40, Visibility = Visibility.Collapsed };
    private readonly HistoryPlaceholder _failure = new();
    private readonly StepButton _previous;
    private readonly StepButton _next;
    private readonly ZoomBar _zoom = new();
    private Button? _read;

    private int _version;

    /// <param name="hasTools">Whether something can be done with the capture from here.</param>
    public CaptureViewer(Desk desk, FinishedFiles finished, bool hasTools)
    {
        (_desk, _finished) = (desk, finished);
        _frame.Children.Add(_picture);
        _frame.Children.Add(_outline);
        _page.Children.Add(_frame);
        // Beside the picture and not in it, or whoever selects something would drag the whole picture away.
        (_text.HorizontalAlignment, _text.VerticalAlignment) = (HorizontalAlignment.Center, VerticalAlignment.Center);
        _page.Children.Add(_text);
        _scroller = new ScrollViewer
        {
            Content = _page, ZoomMode = ZoomMode.Enabled, MinZoomFactor = 1, IsTabStop = true, UseSystemFocusVisuals = true,
            FocusVisualMargin = new Thickness(2), BringIntoViewOnFocusChange = false,
            HorizontalScrollMode = ScrollMode.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollMode = ScrollMode.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        };
        _previous = new StepButton("\uE76B", HorizontalAlignment.Left, () => Stepped?.Invoke(-1));
        _next = new StepButton("\uE76C", HorizontalAlignment.Right, () => Stepped?.Invoke(1));
        _failure.IsHitTestVisible = false;
        foreach (var part in new UIElement[] { _scroller, _failure, _ring, _previous, _next, _zoom }) _stage.Children.Add(part);

        var whole = new Grid();
        whole.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        whole.RowDefinitions.Add(new RowDefinition());
        if (hasTools)
        {
            _tools.VerticalAlignment = VerticalAlignment.Center;
            Header = Ends(Column(0, _name, _about), _tools);
            whole.Children.Add(Header);
        }
        whole.Children.Add(_stage);
        Grid.SetRow(_stage, 1);
        Content = whole;

        ListenToEverything();
        ListenToText();
    }

    /// <summary>Somebody wants to do something with the capture.</summary>
    public event Action<HistoryAction>? Wanted;

    /// <summary>Somebody wants to see what can be done with it. Gets where to show that.</summary>
    public event Action<UIElement, Point>? MenuWanted;

    /// <summary>Somebody wants to see another one, before or after this.</summary>
    public event Action<int>? Stepped;

    /// <summary>Somebody has seen enough of it.</summary>
    public event Action? Left;

    /// <summary>It leaves for another program.</summary>
    public event Action<DragStartingEventArgs>? DragBegun;

    public event Action<DataPackageOperation>? DragEnded;

    public CaptureEntry? Entry { get; private set; }

    /// <summary>What is above the picture, for whoever arranges the window.</summary>
    public FrameworkElement? Header { get; }

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        _tools.Children.Clear();
        HistoryAction[] all =
        [
            HistoryAction.Edit, HistoryAction.Read, HistoryAction.Translate, HistoryAction.Pin, HistoryAction.Save, HistoryAction.Delete,
        ];
        foreach (var action in all)
        {
            var tool = CaptureButtons.Sign(action, one => Wanted?.Invoke(one));
            if (action == HistoryAction.Read) _read = tool;
            _tools.Children.Add(tool);
        }
        ShowReading(_reader.IsLit);
        // What most people are here for.
        var copy = CaptureButtons.Sign(HistoryAction.Copy, one => Wanted?.Invoke(one));
        copy.Content = Row(8, Sign(CaptureButtons.Glyph(HistoryAction.Copy), "ToolSignStyle"), new TextBlock { Text = T("action.copy") });
        (copy.Style, copy.Padding, copy.Margin) = (Look("AccentButtonStyle"), new Thickness(12, 6, 14, 6), new Thickness(8, 0, 0, 0));
        _tools.Children.Add(copy);
        _previous.Introduce($"{T("history.previous")} (←)");
        _next.Introduce($"{T("history.next")} (→)");
        AutomationProperties.SetHelpText(_scroller, T("access.preview.help"));
        AutomationProperties.SetName(_ring, T("history.preview"));
        _zoom.Speak();
        _text.Speak();
    }

    /// <summary>The tool that lights up the text is on.</summary>
    private void ShowReading(bool isOn)
    {
        if (_read is null) return;
        _read.Style = Look(isOn ? "AccentButtonStyle" : "SubtleButtonStyle");
        var name = T(HistoryAction.Read.Title());
        AutomationProperties.SetName(_read, isOn ? Texts.Of("access.on", name) : name);
    }

    /// <summary>Shows a capture, or the same one after something has happened to it.</summary>
    /// <param name="version">Another one stands for other pixels under the same identifier.</param>
    public void Show(CaptureEntry entry, int version, HistoryDates dates, bool hasPrevious, bool hasNext)
    {
        var isSame = Entry?.Id == entry.Id;
        var isNew = !isSame || version != _version;
        (Entry, _version) = (entry, version);
        _name.Text = entry.Name(T);
        _about.Text = Measures(entry.Width, entry.Height, dates);
        var spoken = $"{entry.Name(T)}, {dates.Moment(entry.Date)}";
        AutomationProperties.SetName(_scroller, spoken);
        _previous.Visibility = Shown(hasPrevious);
        _next.Visibility = Shown(hasNext);
        if (!isNew) return;
        ForgetText();
        if (!isSame)
        {
            Clear();
            Speaker.Say(_scroller, spoken);
        }
        Load(entry, version, dates);
    }

    /// <summary>The picture goes, and whatever was on its way.</summary>
    public void Close()
    {
        Entry = null;
        _loading.Cancel();
        ForgetText();
        Clear();
    }

    /// <summary>Everything looks different from now on.</summary>
    public void Renew(HistoryDates dates)
    {
        if (Entry is { } entry) Load(entry, _version, dates);
    }

    // Nobody has walked there, so there is no frame around it.
    public void TakeKeyboard() => _scroller.Focus(FocusState.Pointer);

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    private string Measures(int width, int height, HistoryDates dates) =>
        FormattableString.Invariant($"{width} × {height} · {dates.Moment(Entry!.Date)}");
}
