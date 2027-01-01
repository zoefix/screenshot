namespace Screenshot.Studio.History;

/// <summary>How long captures stay, and how much room they may take up. 0 stands for no limit.</summary>
public readonly record struct HistoryLimits(int Days, int Gigabytes)
{
    public static IReadOnlyList<int> OfferedDays { get; } = [7, 30, 90, 365, 0];

    public static IReadOnlyList<int> OfferedGigabytes { get; } = [1, 2, 5, 10, 0];

    /// <summary>Whether captures could go that may stay at the moment.</summary>
    public bool IsStricterThan(HistoryLimits other) => IsStricter(Days, other.Days) || IsStricter(Gigabytes, other.Gigabytes);

    /// <summary>What there is to choose from. A value that is not on offer, set by hand, still has to show up.</summary>
    public static IReadOnlyList<int> Offered(IReadOnlyList<int> values, int current) =>
        values.Contains(current) ? values : [.. values.Append(current).Where(value => value != 0).Order(), 0];

    private static bool IsStricter(int limit, int other) => limit != 0 && (other == 0 || limit < other);
}
