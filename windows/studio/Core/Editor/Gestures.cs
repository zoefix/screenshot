namespace Screenshot.Studio.Editor;

/// <summary>Counts clicks that come right after each other in the same place.</summary>
/// <param name="time">As long as Windows waits for the next one.</param>
public sealed class ClickCounter(TimeSpan time)
{
    /// <summary>In lengths of the window.</summary>
    private const double Near = 4;

    private TimeSpan _last;
    private (double X, double Y) _place;
    private int _count;

    /// <param name="moment">On any clock that only goes forward.</param>
    public int Press(double x, double y, TimeSpan moment)
    {
        var isNext = _count > 0 && moment - _last <= time && Math.Abs(x - _place.X) <= Near && Math.Abs(y - _place.Y) <= Near;
        (_last, _place, _count) = (moment, (x, y), isNext ? _count + 1 : 1);
        return _count;
    }
}

/// <summary>Two fingers that move the image and make it larger or smaller. What lies between them stays there.</summary>
public sealed class Pinch
{
    private readonly Dictionary<uint, (double X, double Y)> _fingers = [];
    private (double X, double Y) _middle;
    private double _distance;

    /// <summary>More than one finger is down, so nobody is drawing.</summary>
    public bool IsActive => _fingers.Count >= 2;

    public bool IsEmpty => _fingers.Count == 0;

    public void Press(uint finger, double x, double y)
    {
        _fingers[finger] = (x, y);
        Measure();
    }

    public void Release(uint finger)
    {
        _fingers.Remove(finger);
        Measure();
    }

    /// <returns>How much larger the image has to be around a place, and by how much it moves. Null when that is nothing.</returns>
    public (double Factor, double X, double Y, double Dx, double Dy)? Move(uint finger, double x, double y)
    {
        if (!_fingers.ContainsKey(finger)) return null;
        _fingers[finger] = (x, y);
        if (!IsActive) return null;
        var (middle, distance) = (_middle, _distance);
        Measure();
        var factor = distance > 0 ? _distance / distance : 1;
        return (factor, _middle.X, _middle.Y, _middle.X - middle.X, _middle.Y - middle.Y);
    }

    private void Measure()
    {
        if (!IsActive) return;
        var (one, other) = (_fingers.Values.ElementAt(0), _fingers.Values.ElementAt(1));
        _middle = ((one.X + other.X) / 2, (one.Y + other.Y) / 2);
        _distance = Math.Sqrt((one.X - other.X) * (one.X - other.X) + (one.Y - other.Y) * (one.Y - other.Y));
    }
}
