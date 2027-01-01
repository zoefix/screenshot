using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class CaptureJobsTests
{
    private readonly List<FromStudio.Use> _sent = [];
    private readonly CaptureJobs _jobs;

    public CaptureJobsTests() => _jobs = new CaptureJobs(message => _sent.Add((FromStudio.Use)message), TimeSpan.FromMinutes(1));

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    private void Answer(params string[] files) => _jobs.Take(new ToStudio.Used(_sent[^1].Captures, _sent[^1].Action, files));

    [Fact]
    public async Task Ends_when_the_other_program_is_done()
    {
        var job = _jobs.Run(["a", "b"], CaptureAction.Save, Token);
        Check.Same(["a", "b"], Assert.Single(_sent).Captures);
        Assert.False(job.IsCompleted);
        Answer("one.png", "two.png");
        var result = await job;
        Check.Same(["one.png", "two.png"], result.Files);
        Assert.Null(result.Problem);
    }

    [Fact]
    public async Task Somebody_may_want_fewer_pixels()
    {
        var job = _jobs.Run(new FromStudio.Use(["a"], CaptureAction.Copy, 0.5), Token);
        Assert.Equal((CaptureAction.Copy, 0.5), (_sent[0].Action, _sent[0].Scale));
        Answer();
        Assert.Null((await job).Problem);
    }

    [Fact]
    public async Task Says_what_went_wrong()
    {
        var job = _jobs.Run(["a"], CaptureAction.Copy, Token);
        // That is about a picture that somebody has dropped meanwhile.
        Assert.False(_jobs.Take(new ToStudio.Problem("open.failed")));
        Assert.True(_jobs.Take(new ToStudio.Problem("history.gone")));
        Assert.Equal("history.gone", (await job).Problem);
        // Nobody waits for anything now.
        Assert.False(_jobs.Take(new ToStudio.Problem("history.gone")));
    }

    [Fact]
    public async Task One_thing_comes_after_the_other()
    {
        var first = _jobs.Run(["a"], CaptureAction.Export, Token);
        var second = _jobs.Run(["b"], CaptureAction.Export, Token);
        Assert.Single(_sent);
        Answer("a.png");
        Check.Same(["a.png"], (await first).Files);
        while (_sent.Count < 2) await Task.Delay(1, Token);
        Answer("b.png");
        Check.Same(["b.png"], (await second).Files);
    }

    [Fact]
    public async Task Does_not_take_the_answer_to_something_else()
    {
        var job = _jobs.Run(["a"], CaptureAction.Export, Token);
        _jobs.Take(new ToStudio.Used(["a"], CaptureAction.Copy, []));
        _jobs.Take(new ToStudio.Used(["b"], CaptureAction.Export, ["b.png"]));
        Assert.False(job.IsCompleted);
        Answer("a.png");
        Check.Same(["a.png"], (await job).Files);
    }

    [Fact]
    public async Task Nobody_waits_forever()
    {
        var jobs = new CaptureJobs(_ => { }, TimeSpan.FromMilliseconds(5));
        Assert.Equal("history.failed.image.note", (await jobs.Run(["a"], CaptureAction.Pin, Token)).Problem);
        // And then it is the turn of the next one.
        Assert.NotNull((await jobs.Run(["a"], CaptureAction.Pin, Token)).Problem);
    }

    [Fact]
    public async Task What_has_not_begun_can_be_cancelled()
    {
        using var cancelled = new CancellationTokenSource();
        var first = _jobs.Run(["a"], CaptureAction.Save, Token);
        var second = _jobs.Run(["b"], CaptureAction.Save, cancelled.Token);
        await cancelled.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => second);
        Answer("a.png");
        Check.Same(["a.png"], (await first).Files);
        Assert.Single(_sent);
    }
}

public sealed class FinishedFilesTests
{
    private readonly List<string> _deleted = [];
    private readonly FinishedFiles _files;
    private int _made;

    public FinishedFilesTests()
    {
        CaptureJobs? jobs = null;
        jobs = new CaptureJobs(
            message =>
            {
                var order = (FromStudio.Use)message;
                jobs!.Take(new ToStudio.Used(order.Captures, order.Action, [$"{order.Captures[0]}-{++_made}.png"]));
            },
            TimeSpan.FromMinutes(1));
        _files = new FinishedFiles(jobs, _deleted.Add);
    }

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Nothing_is_made_twice()
    {
        Assert.Equal("a-1.png", await _files.Get("a", 1, Token));
        Assert.Equal("a-1.png", await _files.Get("a", 1, Token));
        Assert.Equal("b-2.png", await _files.Get("b", 1, Token));
        // Somebody has drawn on it.
        Assert.Equal("a-3.png", await _files.Get("a", 2, Token));
        Assert.Empty(_deleted);
    }

    [Fact]
    public async Task What_nobody_has_taken_goes_again()
    {
        foreach (var id in new[] { "a", "b", "c" }) await _files.Get(id, 1, Token);
        _files.GiveAway(["b-2.png"]);
        _files.Clear();
        Check.Same(["a-1.png", "c-3.png"], _deleted.Order());
        Assert.Equal("b-4.png", await _files.Get("b", 1, Token));
    }

    [Fact]
    public async Task There_are_never_too_many()
    {
        for (var number = 0; number < 30; number++) await _files.Get($"{number}", 1, Token);
        Assert.Equal(6, _deleted.Count);
        Assert.Equal("0-1.png", _deleted[0]);
    }
}
