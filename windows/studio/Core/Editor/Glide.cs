namespace Screenshot.Studio.Editor;

/// <summary>Goes to where it belongs in a moment, fast at first and then more slowly. It can be sent elsewhere meanwhile.</summary>
public sealed class Glide
{
    /// <summary>After that time about a third of the way is left.</summary>
    private static readonly TimeSpan s_pace = TimeSpan.FromMilliseconds(55);

    /// <summary>Nobody sees less than that.</summary>
    private const double Little = 0.5;

    private (double X, double Y) _now;
    private (double X, double Y) _goal;

    public bool IsMoving { get; private set; }

    /// <summary>Where it is going to be.</summary>
    public (double X, double Y) Goal => _goal;

    public void Begin((double X, double Y) from, (double X, double Y) to)
    {
        (_now, _goal) = (from, to);
        IsMoving = Distance() >= Little;
    }

    /// <summary>It is somewhere else now, and stays there.</summary>
    public void Stop() => IsMoving = false;

    /// <summary>Where it is after some more time.</summary>
    public (double X, double Y) Step(TimeSpan elapsed)
    {
        var rest = Math.Exp(-Math.Max(elapsed.TotalMilliseconds, 0) / s_pace.TotalMilliseconds);
        _now = (_goal.X + (_now.X - _goal.X) * rest, _goal.Y + (_now.Y - _goal.Y) * rest);
        if (Distance() >= Little) return _now;
        IsMoving = false;
        return _now = _goal;
    }

    private double Distance() => Math.Max(Math.Abs(_goal.X - _now.X), Math.Abs(_goal.Y - _now.Y));
}
