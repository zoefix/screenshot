using Screenshot.Studio.History;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class HistoryModelTests
{
    private readonly Shelf _shelf = new();
    private readonly HistoryModel _model;
    private int _changes;

    public HistoryModelTests()
    {
        _model = new HistoryModel(_shelf, Search());
        _model.Changed += () => _changes++;
        _shelf.Put(
            Entries.Of(1, "2026-12-31T15:00", "Edge"), Entries.Of(2, "2026-12-31T14:00", "Excel"), Entries.Of(3, "2026-12-30T13:00", "Edge"),
            Entries.Of(4, "2026-12-29T12:00", "Excel"));
    }

    /// <summary>The numbers of the captures that are shown.</summary>
    private string Shown => string.Join(' ', _model.Shown.Select(entry => int.Parse(entry.Id[^12..])));

    private static HistorySearch Search() => new(
        new HistoryDates("en", true, Entries.Date("2026-12-31T15:30"), TimeZoneInfo.Utc, key => key), key => key);

    private static HistoryChange Only(params int[] numbers) => new(numbers.Select(Entries.Id).ToHashSet());

    [Fact]
    public async Task Reads_everything_first()
    {
        Assert.Null(_model.Days);
        // Nobody knows yet whether there is anything, so nobody may say that there is nothing.
        await _model.Use(Search());
        Assert.Null(_model.Days);
        _shelf.Put(Entries.Of(5, "2026-12-31T15:10") with { IsTemporary = true });
        await _model.Take(HistoryChange.Everything);
        Assert.Equal(("1 2 3 4", 4, 1), (Shown, _model.Count, _changes));
        Assert.Equal(3, _model.Days!.Count);
        Check.Same(["Edge", "Excel"], _model.Apps);
        Assert.Equal("Excel", _model.Find(Entries.Id(4))?.App);
        Assert.Null(_model.Find(Entries.Id(5)));
    }

    [Fact]
    public async Task Keeps_up_with_what_happens()
    {
        await _model.Take(HistoryChange.Everything);
        _shelf.Put(Entries.Of(5, "2026-12-31T15:20", "Teams"), Entries.Of(2, "2026-12-31T14:00", "Excel") with { HasMarks = true });
        _shelf.Remove([Entries.Id(3)]);
        await _model.Take(Only(5, 2, 3));
        Assert.Equal("5 1 2 4", Shown);
        Assert.True(_model.Find(Entries.Id(2))!.HasMarks);
        Check.Same(["Edge", "Excel", "Teams"], _model.Apps);
        // Only these look different now.
        Check.Same([1, 2, 1], new[] { 1, 2, 4 }.Select(number => _model.VersionOf(Entries.Id(number))));
    }

    [Fact]
    public async Task Changes_count_one_after_the_other()
    {
        var first = _model.Take(HistoryChange.Everything);
        _shelf.Put(Entries.Of(5, "2026-12-31T15:20"));
        var second = _model.Take(Only(5));
        _shelf.Remove([Entries.Id(1)]);
        await Task.WhenAll(first, second, _model.Take(Only(1)));
        Assert.Equal("5 2 3 4", Shown);
    }

    [Fact]
    public void Shows_what_somebody_looks_for() => OneThread.Run(async () =>
    {
        await _model.Take(HistoryChange.Everything);
        await _model.Look(new HistoryFilter("edge", null));
        Assert.Equal(("1 3", 4), (Shown, _model.Count));
        // Only the last one of several searches counts.
        var slow = _model.Look(new HistoryFilter("excel", null));
        await _model.Look(new HistoryFilter("", "Edge"));
        await slow;
        Assert.Equal("1 3", Shown);
        var changes = _changes;
        await _model.Look(_model.Filter);
        Assert.Equal(changes, _changes);
    });

    [Fact]
    public async Task A_program_without_captures_cannot_be_chosen_any_more()
    {
        await _model.Take(HistoryChange.Everything);
        await _model.Look(new HistoryFilter("", "Edge"));
        _shelf.Remove([Entries.Id(1), Entries.Id(3)]);
        await _model.Take(Only(1, 3));
        Assert.Equal(("2 4", HistoryFilter.None), (Shown, _model.Filter));
    }

    [Fact]
    public async Task What_comes_next_is_selected_after_deleting()
    {
        await _model.Take(HistoryChange.Everything);
        Assert.Equal(3, await Delete(2));
        Assert.Equal(1, await Delete(3, 4));
        Assert.Equal(1, _model.Selection.Count);
        Assert.Null(await Delete(1));
        Assert.Empty(_model.Shown);

        async Task<int?> Delete(params int[] numbers)
        {
            var ids = numbers.Select(Entries.Id).ToHashSet();
            _shelf.Remove(ids);
            var next = await _model.Forget(ids);
            Assert.Equal(next?.Id, _model.Selection.CurrentId);
            return next is null ? null : int.Parse(next.Id[^12..]);
        }
    }

    [Fact]
    public async Task Leads_from_one_to_the_next()
    {
        await _model.Take(HistoryChange.Everything);
        _model.Selection.Only(Entries.Id(2));
        Assert.Equal(Entries.Id(3), _model.Next(Entries.Id(2), 1)?.Id);
        Assert.Null(_model.Next(Entries.Id(1), -1));
        Assert.Null(_model.Next(Entries.Id(4), 1));
        // Whoever has selected several wants to see those.
        _model.Selection.Press(3, adds: true, extends: false);
        Assert.Equal(Entries.Id(4), _model.Next(Entries.Id(2), 1)?.Id);
        Assert.True(_model.HasSeveral(Entries.Id(4)));
        Assert.False(_model.HasSeveral(Entries.Id(1)));
        Check.Same([Entries.Id(2), Entries.Id(4)], _model.Selected.Select(entry => entry.Id));
    }
}
