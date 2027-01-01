using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>
/// The captures by day. This part shows them and keeps the keyboard with the right one. What the mouse and the keys do is in the other
/// parts.
/// </summary>
internal sealed partial class CaptureGrid : Compound
{
    /// <summary>Until nobody makes the window larger or smaller any more.</summary>
    private static readonly TimeSpan s_rest = TimeSpan.FromMilliseconds(250);

    private readonly HistoryModel _model;
    private readonly CaptureThumbnails _thumbnails;
    private readonly CapturePanel _panel = new()
    {
        Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent), TabFocusNavigation = KeyboardNavigationMode.Once,
    };

    private readonly ScrollViewer _scroller;
    private readonly DispatcherQueueTimer _clock;
    private XamlRoot? _root;

    /// <summary>What was looked for when the captures were shown last. The results of another search begin at the top.</summary>
    private HistoryFilter _filter = HistoryFilter.None;

    public CaptureGrid(HistoryModel model, CaptureThumbnails thumbnails)
    {
        (_model, _thumbnails) = (model, thumbnails);
        _scroller = new ScrollViewer
        {
            Content = _panel, HorizontalScrollMode = ScrollMode.Disabled, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollMode = ScrollMode.Enabled,
            BringIntoViewOnFocusChange = false, IsTabStop = false,
        };
        Content = _scroller;
        AutomationProperties.SetAutomationControlType(_panel, AutomationControlType.List);

        _clock = DispatcherQueue.CreateTimer();
        (_clock.Interval, _clock.IsRepeating) = (s_rest, false);
        _clock.Tick += (_, _) => LoadAll();
        _scroller.ViewChanged += (_, _) => Look();
        _scroller.SizeChanged += (_, _) =>
        {
            Look();
            _clock.Start();
        };
        _panel.Made += Prepare;
        _panel.Appeared += cell =>
        {
            cell.IsSelected = _model.Selection.Contains(cell.Entry!.Id);
            Load(cell);
        };
        _model.Selection.Changed += ShowSelection;
        Loaded += (_, _) =>
        {
            if (_root is not null) return;
            _root = XamlRoot;
            // Another screen may have more or fewer pixels in each point.
            _root.Changed += (_, _) => _clock.Start();
            LoadAll();
        };
        ListenToPointer();
        _panel.KeyDown += OnKeyDown;
        _panel.GettingFocus += OnGettingFocus;
    }

    /// <summary>Somebody wants to do something with what is selected.</summary>
    public event Action<HistoryAction>? Wanted;

    /// <summary>Somebody wants to see what can be done with what is selected. Gets where to show that.</summary>
    public event Action<UIElement, Point>? MenuWanted;

    private double Density => _root?.RasterizationScale ?? 1;

    /// <summary>What screen readers call it.</summary>
    public void Introduce(string name)
    {
        AutomationProperties.SetName(_panel, name);
        AutomationProperties.SetHelpText(_panel, T("access.history.help"));
    }

    /// <summary>On the left and on the right of everything.</summary>
    public void Fit(double edge)
    {
        if (_panel.Edge == edge) return;
        _panel.Edge = edge;
        Show(_panel.Dates);
    }

    /// <summary>The model has changed.</summary>
    public void Show(HistoryDates? dates)
    {
        if (dates is null) return;
        var isNewSearch = _filter != _model.Filter;
        _filter = _model.Filter;
        var hadKeyboard = HasKeyboard;
        var anchor = isNewSearch ? null : Anchor();
        _panel.Pinned = hadKeyboard ? _model.Selection.Current : null;
        _panel.Show(_model.Days ?? [], _model.Shown, dates);
        UpdateLayout();
        if (isNewSearch) Scroll(0);
        else if (anchor is { } before) Restore(before);
        LoadAll();
        // The capture with the keyboard may be gone.
        if (hadKeyboard && !HasKeyboard) TakeKeyboard(FocusState.Programmatic);
    }

    /// <summary>The keyboard goes on in here. Without captures it stays where it is.</summary>
    public bool TakeKeyboard(FocusState how)
    {
        if (_model.Shown.Count == 0) return false;
        var place = _model.Selection.Current ?? FirstInSight();
        _model.Selection.Walk(place, onlyMoves: true, extends: false);
        return GiveKeyboard(place, how);
    }

    /// <summary>Brings a capture into view, with the heading above it if there is room.</summary>
    public void Reveal(int place)
    {
        if (place >= _panel.Layout.Count) return;
        var box = _panel.Layout.Cell(place);
        var (top, height) = (_scroller.VerticalOffset, _scroller.ViewportHeight);
        if (box.Top - CaptureLayout.HeadingHeight < top) Scroll(Math.Max(box.Top - CaptureLayout.HeadingHeight, 0));
        else if (box.Bottom + CaptureCell.Inset > top + height) Scroll(box.Bottom + CaptureCell.Inset - height);
    }

    private bool HasKeyboard => _panel.Cells.Any(cell => cell.FocusState != FocusState.Unfocused);

    private bool GiveKeyboard(int place, FocusState how)
    {
        if (_panel.CellAt(place) is null || _panel.Pinned != place)
        {
            _panel.Pinned = place;
            _panel.InvalidateMeasure();
            _panel.UpdateLayout();
        }
        return _panel.CellAt(place)?.Focus(how) ?? false;
    }

    /// <summary>The first capture that can be seen as a whole, for the arrow keys to begin with.</summary>
    private int FirstInSight()
    {
        var top = _scroller.VerticalOffset;
        var (from, to) = _panel.Layout.CellsBetween(top, top + _scroller.ViewportHeight);
        for (var place = from; place < to; place++)
        {
            if (_panel.Layout.Cell(place).Top >= top) return place;
        }
        return Math.Min(from, _panel.Layout.Count - 1);
    }

    private void Look() => _panel.Look(_scroller.VerticalOffset, _scroller.VerticalOffset + _scroller.ViewportHeight);

    private void Scroll(double offset)
    {
        _scroller.ChangeView(null, offset, null, disableAnimation: true);
        // The news about it come later, but somebody may need what is there right now.
        _panel.Look(offset, offset + _scroller.ViewportHeight);
    }

    /// <summary>The capture at the upper edge, and how far it is from there. Null at the very top, where new captures may push down the others.</summary>
    private (string Id, double Distance)? Anchor()
    {
        var top = _scroller.VerticalOffset;
        if (top <= 1) return null;
        var (from, to) = _panel.Layout.CellsBetween(top, top + _scroller.ViewportHeight);
        for (var place = from; place < to; place++)
        {
            if (_panel.CellAt(place)?.Entry is { } entry) return (entry.Id, _panel.Layout.Cell(place).Top - top);
        }
        return null;
    }

    private void Restore((string Id, double Distance) anchor)
    {
        if (_model.Selection.PlaceOf(anchor.Id) is { } place) Scroll(Math.Max(_panel.Layout.Cell(place).Top - anchor.Distance, 0));
    }

    private void ShowSelection()
    {
        foreach (var cell in _panel.Cells)
        {
            if (cell.Entry is { } entry) cell.IsSelected = _model.Selection.Contains(entry.Id);
        }
    }

    // Pictures

    private void LoadAll()
    {
        foreach (var cell in _panel.Cells) Load(cell);
    }

    private void Load(CaptureCell cell)
    {
        // Nobody knows yet how many pixels there are.
        if (_root is null || cell.Entry is not { } entry) return;
        var layout = _panel.Layout;
        var width = Math.Max((int)Math.Round((layout.CellWidth - 2 * CaptureCell.Inset) * Density), 1);
        var height = Math.Max((int)Math.Round((layout.CellHeight - CaptureLayout.CaptionHeight - 2 * CaptureCell.Inset) * Density), 1);
        _thumbnails.Load(cell, new PictureKey(entry.Id, _model.VersionOf(entry.Id), width, height), Density);
    }

    // For those who cannot see it

    private void Prepare(CaptureCell cell)
    {
        cell.CanDrag = true;
        cell.DragStarting += (_, args) => OnDragStarting(cell, args);
        cell.DropCompleted += (_, args) => DragEnded?.Invoke(args.DropResult);
        cell.Requested += Answer;
    }

    private void Answer(CaptureCell cell, CellRequest request)
    {
        switch (request)
        {
            case CellRequest.Open:
                _model.Selection.Point(cell.Place);
                Wanted?.Invoke(HistoryAction.Preview);
                break;
            case CellRequest.Select:
                _model.Selection.Walk(cell.Place, onlyMoves: false, extends: false);
                break;
            case CellRequest.Add when !cell.IsSelected:
            case CellRequest.Remove when cell.IsSelected:
                _model.Selection.Press(cell.Place, adds: true, extends: false);
                break;
        }
    }
}
