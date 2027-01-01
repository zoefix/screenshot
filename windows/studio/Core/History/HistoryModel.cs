namespace Screenshot.Studio.History;

/// <summary>
/// The captures on this computer as the window shows them: those that the user is looking for, sorted by day, and up to date with whatever
/// the app, the editor or a cleaning does to them. Everything happens on the thread that calls it, except for reading and searching.
/// </summary>
public sealed class HistoryModel
{
    private readonly ICaptureStore _store;
    private readonly Dictionary<string, int> _versions = [];
    private IReadOnlyList<CaptureEntry> _entries = [];
    private HistorySearch _search;
    private CancellationTokenSource _looking = new();
    private Task _last = Task.CompletedTask;
    private bool _hasRead;

    public HistoryModel(ICaptureStore store, HistorySearch search) => (_store, _search) = (store, search);

    /// <summary>The days and everything else here are different now.</summary>
    public event Action? Changed;

    /// <summary>Null until the captures were read for the first time.</summary>
    public IReadOnlyList<HistoryDay>? Days { get; private set; }

    /// <summary>All captures that are shown, the newest first.</summary>
    public IReadOnlyList<CaptureEntry> Shown { get; private set; } = [];

    /// <summary>Every program that there is a capture of.</summary>
    public IReadOnlyList<string> Apps { get; private set; } = [];

    /// <summary>Of all captures, whether they are shown or not.</summary>
    public int Count => _entries.Count;

    public HistoryFilter Filter { get; private set; } = HistoryFilter.None;

    public CaptureSelection Selection { get; } = new();

    public IEnumerable<CaptureEntry> Selected => Selection.Count == 0 ? [] : Shown.Where(entry => Selection.Contains(entry.Id));

    /// <summary>Another version stands for other pixels under the same identifier.</summary>
    public int VersionOf(string id) => _versions.GetValueOrDefault(id);

    /// <summary>Null when it is gone, whether it is shown or not.</summary>
    public CaptureEntry? Find(string id) => _entries.FirstOrDefault(entry => entry.Id == id);

    // Keeping up

    /// <summary>Reads what has changed, one change after the other. Ends when the window could show it.</summary>
    public Task Take(HistoryChange change) => _last = Follow(_last, change);

    /// <summary>Another language, another day or another clock.</summary>
    public Task Use(HistorySearch search)
    {
        _search = search;
        return Arrange();
    }

    public Task Look(HistoryFilter filter)
    {
        if (filter == Filter) return Task.CompletedTask;
        Filter = filter;
        return Arrange();
    }

    /// <summary>Takes captures out of the window that were deleted. What takes their place is selected.</summary>
    /// <returns>The one that is selected now.</returns>
    public async Task<CaptureEntry?> Forget(IReadOnlySet<string> ids)
    {
        var all = Shown;
        var last = 0;
        for (var place = 0; place < all.Count; place++)
        {
            if (ids.Contains(all[place].Id)) last = place;
        }
        var next = all.Skip(last).FirstOrDefault(entry => !ids.Contains(entry.Id))
            ?? all.Take(last).LastOrDefault(entry => !ids.Contains(entry.Id));
        await Take(new HistoryChange(ids));
        if (next is null || Selection.PlaceOf(next.Id) is null) return null;
        Selection.Only(next.Id);
        return next;
    }

    /// <summary>The capture before or after another one: among those that are selected if there are several, or among all.</summary>
    /// <returns>Null when there is none in that direction.</returns>
    public CaptureEntry? Next(string id, int distance)
    {
        IReadOnlyList<CaptureEntry> choices = HasSeveral(id) ? [.. Selected] : Shown;
        for (var place = 0; place < choices.Count; place++)
        {
            if (choices[place].Id != id) continue;
            return place + distance >= 0 && place + distance < choices.Count ? choices[place + distance] : null;
        }
        return null;
    }

    /// <summary>Whether a capture is one of several that are selected.</summary>
    public bool HasSeveral(string id) => Selection.Count > 1 && Selection.Contains(id);

    private async Task Follow(Task before, HistoryChange change)
    {
        // Whatever became of it, this one still counts.
        await Task.WhenAny(before);
        var found = await Task.Run(() => Read(change));
        var entries = change.Ids is { } ids
            ? _entries.Where(entry => !ids.Contains(entry.Id)).Concat(found)
                .OrderByDescending(entry => entry.Date).ThenBy(entry => entry.Id, StringComparer.Ordinal)
            : found.AsEnumerable();
        _entries = [.. entries];
        _hasRead = true;
        foreach (var id in change.Ids ?? _entries.Select(entry => entry.Id)) _versions[id] = VersionOf(id) + 1;
        Apps = HistorySearch.Apps(_entries);
        if (Filter.App is { } app && !Apps.Contains(app)) Filter = Filter with { App = null };
        await Arrange();
    }

    private List<CaptureEntry> Read(HistoryChange change)
    {
        var found = change.Ids is { } ids ? ids.Select(_store.Entry).OfType<CaptureEntry>() : _store.Entries();
        return [.. found.Where(entry => !entry.IsTemporary)];
    }

    /// <summary>Finds what the user is looking for. Only the last one of several searches counts.</summary>
    private async Task Arrange()
    {
        // Until then nobody knows whether there are any.
        if (!_hasRead) return;
        _looking.Cancel();
        var looking = _looking = new CancellationTokenSource();
        var (entries, filter, search) = (_entries, Filter, _search);
        var days = await Task.Run(() => search.Days(entries, filter, looking.Token));
        if (days is null || looking.IsCancellationRequested) return;
        Days = days;
        Shown = [.. days.SelectMany(day => day.Entries)];
        Selection.Follow([.. Shown.Select(entry => entry.Id)]);
        Changed?.Invoke();
    }
}
