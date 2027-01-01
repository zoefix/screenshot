namespace Screenshot.Studio.Movies;

public static class MovieTimes
{
    /// <summary><c>1:02.4</c>: minutes, seconds and tenths. A moment that has not come yet does not show.</summary>
    public static string Text(double seconds)
    {
        // A little more, or a third of a second would be a tenth too early because of how numbers are kept.
        var tenths = (long)Math.Floor(Math.Max(double.IsFinite(seconds) ? seconds : 0, 0) * 10 + 1e-6);
        return FormattableString.Invariant($"{tenths / 600}:{tenths / 10 % 60:00}.{tenths % 10}");
    }
}
