using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>
/// All captures that were found, below each other. Only those in sight and a few around them are really there, and what goes out of sight
/// is used again, so it makes no difference how many there are.
/// </summary>
internal sealed partial class CapturePanel : Panel
{
    /// <summary>How much further than what can be seen captures are there already, compared with the height of the window.</summary>
    private const double Ahead = 0.6;

    private readonly Dictionary<int, CaptureCell> _cells = [];
    private readonly Dictionary<int, TextBlock> _headings = [];
    private readonly Stack<CaptureCell> _spareCells = [];
    private readonly Stack<TextBlock> _spareHeadings = [];
    private readonly Border _band = new() { Style = Parts.Look("BandStyle"), Visibility = Visibility.Collapsed };
    private IReadOnlyList<HistoryDay> _days = [];
    private IReadOnlyList<CaptureEntry> _shown = [];
    private HistoryDates? _dates;
    private (double Top, double Bottom) _view;
    private Box _frame;

    public CapturePanel()
    {
        Canvas.SetZIndex(_band, 1);
        Children.Add(_band);
    }

    /// <summary>A capture is there now, or another one in the same place. Its cell has no picture yet, or an old one.</summary>
    public event Action<CaptureCell>? Appeared;

    /// <summary>A new cell, before it is used for the first time.</summary>
    public event Action<CaptureCell>? Made;

    /// <summary>On the left and on the right.</summary>
    public double Edge { get; set; }

    public CaptureLayout Layout { get; private set; } = new(0, 0, []);

    public IEnumerable<CaptureCell> Cells => _cells.Values;

    public HistoryDates? Dates => _dates;

    /// <summary>The place of the capture that stays there wherever somebody looks, because it has the keyboard.</summary>
    public int? Pinned { get; set; }

    /// <summary>What somebody is drawing to select several captures. Null for nothing.</summary>
    public Box? Band
    {
        set
        {
            _band.Visibility = value is null ? Visibility.Collapsed : Visibility.Visible;
            _frame = value ?? default;
            InvalidateMeasure();
        }
    }

    public CaptureCell? CellAt(int place) => _cells.GetValueOrDefault(place);

    /// <summary>Other captures, or the same ones after something has happened to them.</summary>
    public void Show(IReadOnlyList<HistoryDay> days, IReadOnlyList<CaptureEntry> shown, HistoryDates dates)
    {
        (_days, _shown, _dates) = (days, shown, dates);
        Renew(Layout.Width);
        // What is in the same place may be something else now.
        foreach (var heading in _headings.Values) Put(heading);
        _headings.Clear();
        InvalidateMeasure();
    }

    /// <summary>Another part is in sight, or the window has another height.</summary>
    public void Look(double top, double bottom)
    {
        _view = (top, bottom);
        // Early enough that nobody ever sees an empty place.
        var near = (bottom - top) * Ahead / 2;
        var (from, to) = Layout.CellsBetween(top - near, bottom + near);
        if (from == to || !_cells.ContainsKey(from) || !_cells.ContainsKey(to - 1)) InvalidateMeasure();
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        if (availableSize.Width != Layout.Width && double.IsFinite(availableSize.Width)) Renew(availableSize.Width);
        Realize();
        foreach (var cell in _cells.Values) cell.Measure(new Size(Layout.CellWidth, Layout.CellHeight));
        foreach (var (day, heading) in _headings) heading.Measure(SizeOf(Layout.Heading(day)));
        _band.Measure(SizeOf(_frame));
        // Clicks beside and below the captures count as well.
        return new Size(Layout.Width, Math.Max(Layout.Height, _view.Bottom - _view.Top));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        foreach (var (place, cell) in _cells) cell.Arrange(RectOf(Layout.Cell(place)));
        foreach (var (day, heading) in _headings) heading.Arrange(RectOf(Layout.Heading(day)));
        _band.Arrange(RectOf(_frame));
        return finalSize;
    }

    protected override AutomationPeer OnCreateAutomationPeer() => new CapturePanelPeer(this);

    private static Size SizeOf(Box box) => new(box.Width, box.Height);

    private static Rect RectOf(Box box) => new(box.Left, box.Top, box.Width, box.Height);

    private void Renew(double width) => Layout = new CaptureLayout(width, Edge, [.. _days.Select(day => day.Entries.Count)]);

    /// <summary>Makes sure that everything is there that somebody can see.</summary>
    private void Realize()
    {
        var ahead = (_view.Bottom - _view.Top) * Ahead;
        var (top, bottom) = (_view.Top - ahead, _view.Bottom + ahead);
        RealizeCells(Layout.CellsBetween(top, bottom));
        RealizeHeadings(Layout.DaysBetween(top, bottom));
    }

    private void RealizeCells((int From, int To) range)
    {
        // A capture keeps its cell wherever it goes, and with it its picture.
        Dictionary<string, CaptureCell> loose = [];
        foreach (var (place, cell) in _cells.ToList())
        {
            var isInPlace = IsNeeded(place) && _shown[place].Id == cell.Entry?.Id;
            if (isInPlace) continue;
            _cells.Remove(place);
            if (cell.Entry is { } entry) loose[entry.Id] = cell;
            else Put(cell);
        }
        for (var place = range.From; place < range.To; place++) Fill(place);
        if (Pinned is { } pinned && pinned < _shown.Count) Fill(pinned);
        foreach (var cell in loose.Values) Put(cell);

        bool IsNeeded(int place) => (place >= range.From && place < range.To) || (place == Pinned && place < _shown.Count);

        void Fill(int place)
        {
            var entry = _shown[place];
            if (!_cells.TryGetValue(place, out var cell)) cell = loose.Remove(entry.Id, out var known) ? known : Take();
            _cells[place] = cell;
            if (cell.Entry == entry && cell.Place == place && cell.Dates == _dates) return;
            cell.Show(entry, place, _dates!);
            AutomationProperties.SetPositionInSet(cell, place + 1);
            AutomationProperties.SetSizeOfSet(cell, _shown.Count);
            Appeared?.Invoke(cell);
        }
    }

    private CaptureCell Take()
    {
        if (_spareCells.TryPop(out var spare))
        {
            spare.Visibility = Visibility.Visible;
            return spare;
        }
        var cell = new CaptureCell();
        Children.Add(cell);
        Made?.Invoke(cell);
        return cell;
    }

    private void Put(CaptureCell cell)
    {
        cell.Leave();
        cell.Visibility = Visibility.Collapsed;
        _spareCells.Push(cell);
    }

    private void RealizeHeadings((int From, int To) range)
    {
        foreach (var (day, heading) in _headings.ToList())
        {
            if (day >= range.From && day < range.To) continue;
            _headings.Remove(day);
            Put(heading);
        }
        for (var day = range.From; day < range.To; day++)
        {
            if (_headings.ContainsKey(day)) continue;
            if (_spareHeadings.TryPop(out var heading)) heading.Visibility = Visibility.Visible;
            else Children.Add(heading = Words("", "DayStyle"));
            heading.Text = _dates!.Title(_days[day].Date);
            _headings[day] = heading;
        }
    }

    private void Put(TextBlock heading)
    {
        heading.Visibility = Visibility.Collapsed;
        _spareHeadings.Push(heading);
    }
}
