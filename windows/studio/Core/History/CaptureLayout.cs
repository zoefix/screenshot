namespace Screenshot.Studio.History;

/// <summary>Where a key leads.</summary>
public enum Direction
{
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

/// <summary>
/// Where the captures go: day by day, each below its heading. All of them are equally large, and as many as fit are next to each other. All
/// of it is known without anything being there, so only what is in sight has to be. Lengths are points.
/// </summary>
public sealed class CaptureLayout
{
    public const double HeadingHeight = 44;

    /// <summary>Room for the name and the time below a picture.</summary>
    public const double CaptionHeight = 44;

    private const double Gap = 8;
    private const double DayGap = 20;
    private const double Ending = 24;
    private const double SmallestWidth = 176;

    /// <summary>Of the part with the picture, height to width.</summary>
    private const double Proportion = 0.72;

    private readonly double _margin;
    private readonly int[] _starts;
    private readonly double[] _tops;

    /// <param name="width">Of the window.</param>
    /// <param name="margin">On the left and on the right.</param>
    /// <param name="days">How many captures there are on each day.</param>
    public CaptureLayout(double width, double margin, IReadOnlyList<int> days)
    {
        (Width, _margin) = (width, margin);
        var room = Math.Max(width - 2 * margin, SmallestWidth);
        Columns = Math.Max((int)((room + Gap) / (SmallestWidth + Gap)), 1);
        CellWidth = Math.Floor((room - Gap * (Columns - 1)) / Columns);
        CellHeight = Math.Round(CellWidth * Proportion) + CaptionHeight;
        (_starts, _tops) = (new int[days.Count + 1], new double[days.Count + 1]);
        for (var day = 0; day < days.Count; day++)
        {
            var rows = (days[day] + Columns - 1) / Columns;
            _starts[day + 1] = _starts[day] + days[day];
            _tops[day + 1] = _tops[day] + HeadingHeight + rows * (CellHeight + Gap) - Gap + DayGap;
        }
        Height = Count == 0 ? 0 : _tops[^1] - DayGap + Ending;
    }

    public double Width { get; }

    /// <summary>Of everything.</summary>
    public double Height { get; }

    public int Columns { get; }

    public double CellWidth { get; }

    public double CellHeight { get; }

    public int Count => _starts[^1];

    public int Days => _starts.Length - 1;

    public Box Heading(int day) => new(_margin, _tops[day], Math.Max(Width - 2 * _margin, 0), HeadingHeight);

    public Box Cell(int place)
    {
        var day = DayOf(place);
        var (row, column) = Math.DivRem(place - _starts[day], Columns);
        return new Box(_margin + column * (CellWidth + Gap), _tops[day] + HeadingHeight + row * (CellHeight + Gap), CellWidth, CellHeight);
    }

    /// <summary>The day that a capture belongs to.</summary>
    public int DayOf(int place)
    {
        var found = Array.BinarySearch(_starts, place);
        // Otherwise it is the day before the first one that begins later.
        return found >= 0 ? Math.Min(found, Days - 1) : ~found - 1;
    }

    /// <summary>The captures that touch this part of the window, from the first one to the one after the last.</summary>
    public (int From, int To) CellsBetween(double top, double bottom)
    {
        if (Count == 0 || bottom <= top) return (0, 0);
        var (first, last) = DaysBetween(top, bottom);
        if (first == last) return (0, 0);
        var from = _starts[first] + RowAt(first, top) * Columns;
        // The row that the lower edge lies in counts as well.
        var to = _starts[last - 1] + (RowAt(last - 1, bottom) + 1) * Columns;
        return (Math.Min(from, _starts[first + 1]), Math.Min(to, _starts[last]));
    }

    /// <summary>The same with days.</summary>
    public (int From, int To) DaysBetween(double top, double bottom)
    {
        if (Count == 0 || bottom <= top || bottom <= 0 || top >= Height) return (0, 0);
        return (DayAt(top), DayAt(bottom) + 1);
    }

    /// <summary>The capture at a position, if there is one.</summary>
    public int? PlaceAt(double x, double y)
    {
        var (from, to) = CellsBetween(y, y + 1);
        for (var place = from; place < to; place++)
        {
            if (Cell(place).Contains(x, y)) return place;
        }
        return null;
    }

    /// <summary>All captures that a frame touches.</summary>
    public IEnumerable<int> Within(Box frame)
    {
        var (from, to) = CellsBetween(frame.Top, frame.Bottom);
        return Enumerable.Range(from, to - from).Where(place => Cell(place).Meets(frame));
    }

    /// <summary>Where a key leads from a capture. The same one when there is nothing in that direction.</summary>
    /// <param name="page">The height of the window.</param>
    public int Step(int place, Direction direction, double page)
    {
        switch (direction)
        {
            case Direction.Left: return Math.Max(place - 1, 0);
            case Direction.Right: return Math.Min(place + 1, Count - 1);
            case Direction.Up: return Above(place) ?? place;
            case Direction.Down: return Below(place) ?? place;
            case Direction.First: return 0;
            case Direction.Last: return Count - 1;
        }
        // As far as a page reaches, but at least one row.
        var start = Cell(place).Top;
        var next = place;
        while ((direction == Direction.PageUp ? Above(next) : Below(next)) is { } further)
        {
            if (next != place && Math.Abs(Cell(further).Top - start) > page - CellHeight) break;
            next = further;
        }
        return next;
    }

    /// <summary>In the same column of the row above, which may belong to another day and be shorter.</summary>
    private int? Above(int place)
    {
        var day = DayOf(place);
        var column = (place - _starts[day]) % Columns;
        if (place - Columns >= _starts[day]) return place - Columns;
        if (day == 0) return null;
        var lastRow = (_starts[day] - _starts[day - 1] - 1) / Columns;
        return Math.Min(_starts[day - 1] + lastRow * Columns + column, _starts[day] - 1);
    }

    private int? Below(int place)
    {
        var day = DayOf(place);
        var (row, column) = Math.DivRem(place - _starts[day], Columns);
        var count = _starts[day + 1] - _starts[day];
        if (row < (count - 1) / Columns) return Math.Min(place + Columns, _starts[day + 1] - 1);
        return day + 1 < Days ? Math.Min(_starts[day + 1] + column, _starts[day + 2] - 1) : null;
    }

    private int DayAt(double y)
    {
        var found = Array.BinarySearch(_tops, y);
        return Math.Clamp(found >= 0 ? found : ~found - 1, 0, Days - 1);
    }

    /// <summary>A position above all rows of a day belongs to the first one.</summary>
    private int RowAt(int day, double y) => Math.Max((int)Math.Floor((y - _tops[day] - HeadingHeight) / (CellHeight + Gap)), 0);
}
