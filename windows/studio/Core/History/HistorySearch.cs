using System.Runtime.CompilerServices;
using Screenshot.Studio.Finding;

namespace Screenshot.Studio.History;

/// <summary>The captures of one day, the newest first.</summary>
public sealed record HistoryDay(DateOnly Date, IReadOnlyList<CaptureEntry> Entries);

/// <summary>What the user wants to see of the history.</summary>
/// <param name="Query">Words that all have to appear in the name of the program, in the image, in the date or in the kind of capture.</param>
/// <param name="App">Null stands for all programs.</param>
public sealed record HistoryFilter(string Query, string? App)
{
    public static HistoryFilter None { get; } = new("", null);

    public bool IsEmpty => App is null && string.IsNullOrWhiteSpace(Query);
}

/// <summary>Finds captures and sorts them by day. Any thread may use it.</summary>
/// <param name="text">The text for a key.</param>
public sealed class HistorySearch(HistoryDates dates, Func<string, string> text)
{
    /// <summary>What is compared, for as long as the capture is in memory.</summary>
    private readonly ConditionalWeakTable<CaptureEntry, string> _folded = new();

    /// <param name="entries">From the newest to the oldest.</param>
    /// <returns>Null when nobody waits for it any more.</returns>
    public IReadOnlyList<HistoryDay>? Days(IReadOnlyList<CaptureEntry> entries, HistoryFilter filter, CancellationToken token)
    {
        var words = Folding.Fold(filter.Query).Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
        List<HistoryDay> days = [];
        List<CaptureEntry> found = [];
        DateOnly? current = null;
        // The words that the date of the current day does not answer.
        string[] rest = [];
        foreach (var entry in entries)
        {
            if (token.IsCancellationRequested) return null;
            if (filter.App is { } app && entry.App != app) continue;
            var day = dates.DayOf(entry.Date);
            if (day != current)
            {
                Finish();
                current = day;
                var names = words.Length == 0 ? "" : Folding.Fold(dates.Words(day));
                rest = [.. words.Where(word => !names.Contains(word, StringComparison.Ordinal))];
            }
            if (rest.Length == 0 || HasAll(entry, rest)) found.Add(entry);
        }
        Finish();
        return days;

        void Finish()
        {
            if (current is not { } day || found.Count == 0) return;
            days.Add(new HistoryDay(day, found));
            found = [];
        }
    }

    /// <summary>Every program that there is a capture of.</summary>
    public static IReadOnlyList<string> Apps(IEnumerable<CaptureEntry> entries) =>
        [.. entries.Select(entry => entry.App).OfType<string>().Distinct().Order(StringComparer.InvariantCultureIgnoreCase)];

    private bool HasAll(CaptureEntry entry, string[] words)
    {
        var folded = _folded.GetValue(entry, one => Folding.Fold($"{one.App}\n{text(one.Kind.Text())}\n{one.Text}"));
        return words.All(word => folded.Contains(word, StringComparison.Ordinal));
    }
}
