using System.Collections.Concurrent;
using System.Globalization;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Tests;

/// <summary>Made-up captures.</summary>
internal static class Entries
{
    public static string Id(int number) => $"0A1B2C3D-0000-4000-8000-{number:D12}";

    /// <param name="date">In UTC, such as <c>2026-12-31T15:26</c>.</param>
    public static CaptureEntry Of(int number, string date, string? app = null, CaptureKind kind = CaptureKind.Window) =>
        new(Id(number), Date(date), kind, 400, 200, 2, OutputStyle.Plain) { App = app };

    public static DateTimeOffset Date(string date) => DateTimeOffset.Parse($"{date}Z", CultureInfo.InvariantCulture);
}

/// <summary>A history that is only in memory.</summary>
internal sealed class Shelf : ICaptureStore
{
    private readonly ConcurrentDictionary<string, CaptureEntry> _entries = new();

    public void Put(params IEnumerable<CaptureEntry> entries)
    {
        foreach (var entry in entries) _entries[entry.Id] = entry;
    }

    public IReadOnlyList<CaptureEntry> Entries() => [.. _entries.Values.OrderByDescending(entry => entry.Date)];

    public CaptureEntry? Entry(string id) => _entries.GetValueOrDefault(id);

    public CaptureFiles? Files(string id) => null;

    public bool Remove(IReadOnlyCollection<string> ids)
    {
        foreach (var id in ids) _entries.TryRemove(id, out _);
        return true;
    }

    public bool RemoveAll()
    {
        _entries.Clear();
        return true;
    }

    public int CountOutdated(int days, int gigabytes) => 0;

    public void Clean(int days, int gigabytes)
    {
    }

    public long Size() => 0;
}
