using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Animation;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>What a picture was loaded for. Another version stands for other pixels under the same identifier.</summary>
/// <param name="Width">The room for it in pixels, like the height.</param>
internal readonly record struct PictureKey(string Id, int Version, int Width, int Height);

/// <summary>A capture among others: its picture, and below it what it shows and when that was. It is used again for other captures.</summary>
public sealed partial class CaptureCell : Control
{
    /// <summary>Around the picture, in points.</summary>
    internal const double Inset = 10;

    private static readonly TimeSpan s_fade = TimeSpan.FromMilliseconds(140);

    private TextBlock? _name;
    private TextBlock? _time;
    private FontIcon? _missing;
    private FontIcon? _long;
    private FontIcon? _marks;
    private FrameworkElement? _stage;
    private FrameworkElement? _outline;
    private Image? _picture;
    private Storyboard? _fade;

    private LoadedPicture? _loaded;

    /// <summary>Points for each pixel of the picture, at most. Small pictures stay small.</summary>
    private double _largest = 1;
    private bool _isSelected;
    private bool _isHovered;
    private bool _isEmpty;

    public CaptureCell() => SizeChanged += (_, _) => Fit();

    /// <summary>Somebody who cannot see it wants to do something with it, such as open or select it. Gets what that is.</summary>
    internal event Action<CaptureCell, CellRequest>? Requested;

    internal CaptureEntry? Entry { get; private set; }

    /// <summary>Its number among all captures that are shown.</summary>
    internal int Place { get; private set; }

    /// <summary>What its date was written with.</summary>
    internal HistoryDates? Dates { get; private set; }

    /// <summary>What was loaded for it, or is about to be.</summary>
    internal PictureKey? Wanted { get; set; }

    internal CancellationTokenSource? Loading { get; set; }

    internal bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected == value) return;
            _isSelected = value;
            VisualStateManager.GoToState(this, value ? "Selected" : "Unselected", false);
            FrameworkElementAutomationPeer.FromElement(this)?.RaiseAutomationEvent(
                value ? AutomationEvents.SelectionItemPatternOnElementAddedToSelection
                    : AutomationEvents.SelectionItemPatternOnElementRemovedFromSelection);
        }
    }

    internal bool IsHovered
    {
        get => _isHovered;
        set
        {
            if (_isHovered == value) return;
            _isHovered = value;
            VisualStateManager.GoToState(this, value ? "PointerOver" : "Normal", false);
        }
    }

    /// <summary>What screen readers say: what it shows, how it was taken, when, and how large it is.</summary>
    internal string Spoken
    {
        get
        {
            if (Entry is not { } entry || Dates is null) return "";
            List<string> parts = [entry.Name(T)];
            if (entry.App is not null) parts.Add(T(entry.Kind.Text()));
            if (entry.HasMarks) parts.Add(T("history.marked"));
            parts.Add(Dates.Moment(entry.Date));
            parts.Add(Measures(entry));
            return string.Join(", ", parts);
        }
    }

    /// <summary>Another capture, or the same one after something has happened to it.</summary>
    internal void Show(CaptureEntry entry, int place, HistoryDates dates)
    {
        (Entry, Place, Dates) = (entry, place, dates);
        ToolTipService.SetToolTip(this, $"{entry.Name(T)}\n{dates.Moment(entry.Date)} · {Measures(entry)}");
        Describe();
    }

    /// <summary>Gives the picture, which belongs to the cell from now on. Until then the one before stays.</summary>
    /// <param name="isWhole">There are no more pixels than these.</param>
    /// <param name="density">Pixels that the screen has for each point.</param>
    internal void Fill(LoadedPicture picture, bool isWhole, double density)
    {
        var before = _loaded;
        (_loaded, _isEmpty) = (picture, false);
        _largest = isWhole ? 1 / Math.Max(Entry?.Scale ?? 1, 1) : 1 / density;
        Describe();
        before?.Dispose();
        if (before is null) Appear();
    }

    /// <summary>There is no picture to show, and none will come.</summary>
    internal void ShowNothing()
    {
        _isEmpty = _loaded is null;
        Describe();
    }

    /// <summary>Nobody sees it any more, so the picture goes.</summary>
    internal void Leave()
    {
        Loading?.Cancel();
        (Loading, Wanted, Entry, _isEmpty) = (null, null, null, false);
        IsSelected = IsHovered = false;
        if (_picture is not null) _picture.Source = null;
        _loaded?.Dispose();
        _loaded = null;
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new CaptureCellPeer(this);

    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        _name = GetTemplateChild("NameText") as TextBlock;
        _time = GetTemplateChild("TimeText") as TextBlock;
        _missing = GetTemplateChild("Missing") as FontIcon;
        _long = GetTemplateChild("LongSign") as FontIcon;
        _marks = GetTemplateChild("MarksSign") as FontIcon;
        _stage = GetTemplateChild("Stage") as FrameworkElement;
        _outline = GetTemplateChild("Outline") as FrameworkElement;
        _picture = GetTemplateChild("Picture") as Image;
        VisualStateManager.GoToState(this, _isSelected ? "Selected" : "Unselected", false);
        VisualStateManager.GoToState(this, _isHovered ? "PointerOver" : "Normal", false);
        Describe();
    }

    internal void Ask(CellRequest request) => Requested?.Invoke(this, request);

    private static string Measures(CaptureEntry entry) => FormattableString.Invariant($"{entry.Width} × {entry.Height}");

    private void Describe()
    {
        if (Entry is not { } entry || Dates is null || _name is null || _time is null || _picture is null) return;
        _name.Text = entry.Name(T);
        _time.Text = Dates.Time(entry.Date);
        _long!.Visibility = Shown(entry.Kind == CaptureKind.Long);
        _marks!.Visibility = Shown(entry.HasMarks);
        _missing!.Visibility = Shown(_isEmpty);
        // A transparent image has its corners and its shadow already.
        _outline!.Visibility = Shown(_loaded is not null && entry.Style != OutputStyle.Transparent);
        _picture.Source = _loaded?.Source;
        Fit();
    }

    /// <summary>As large as there is room for.</summary>
    private void Fit()
    {
        if (_picture is null || _loaded is null) return;
        var (width, height) = (ActualWidth - 2 * Inset, ActualHeight - CaptureLayout.CaptionHeight - 2 * Inset);
        var factor = Math.Min(Math.Min(width / _loaded.Width, height / _loaded.Height), _largest);
        if (factor <= 0) return;
        (_picture.Width, _picture.Height) = (_loaded.Width * factor, _loaded.Height * factor);
    }

    private void Appear()
    {
        if (_stage is null || Motion.IsCalm) return;
        if (_fade is null)
        {
            var fade = new DoubleAnimation { From = 0, To = 1, Duration = s_fade };
            Storyboard.SetTarget(fade, _stage);
            Storyboard.SetTargetProperty(fade, "Opacity");
            _fade = new Storyboard { Children = { fade } };
        }
        _fade.Begin();
    }

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
