using Screenshot.Studio.Bridging;
using Screenshot.Studio.Reading;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class PictureReaderTests
{
    private readonly PictureReader _reader = new();
    private readonly TaskCompletionSource<PictureWords> _answer = new();
    private int _asked;
    private int _changes;

    public PictureReaderTests() => _reader.Changed += () => _changes++;

    private Task<ReadOutcome> Read() => _reader.Read(token =>
    {
        _asked++;
        token.Register(() => _answer.TrySetCanceled(token));
        return _answer.Task;
    });

    [Fact]
    public async Task Reads_a_picture_once()
    {
        var (first, second) = (Read(), Read());
        Assert.True(_reader.IsReading);
        Assert.Null(_reader.Words);
        _answer.SetResult(PictureWordsTests.Page());
        Assert.Equal((ReadOutcome.Found, ReadOutcome.Found), (await first, await second));
        Assert.Equal(ReadOutcome.Found, await Read());
        Assert.Equal((1, 2, false), (_asked, _changes, _reader.IsReading));
        Assert.NotNull(_reader.Words);
        _reader.Reset();
    }

    [Fact]
    public async Task Knows_when_there_is_nothing()
    {
        _answer.SetResult(PictureWordsTests.Page(isEmpty: true));
        Assert.Equal(ReadOutcome.Nothing, await Read());
        Assert.Equal(ReadOutcome.Nothing, await Read());
        Assert.Equal(1, _asked);
        _reader.Reset();
    }

    [Fact]
    public async Task Tries_again_after_a_failure()
    {
        var failing = _reader.Read(_ => Task.FromException<PictureWords>(new BridgeException("failed")));
        Assert.Equal((ReadOutcome.Failed, false), (await failing, _reader.IsReading));
        _answer.SetResult(PictureWordsTests.Page());
        Assert.Equal(ReadOutcome.Found, await Read());
        _reader.Reset();
    }

    [Fact]
    public async Task Another_picture_ends_everything()
    {
        _reader.IsLit = true;
        var reading = Read();
        _reader.Reset();
        Assert.Equal(ReadOutcome.Stopped, await reading);
        Assert.Equal((false, false), (_reader.IsLit, _reader.IsReading));
        Assert.Null(_reader.Words);
        var before = _changes;
        _reader.Reset();
        Assert.Equal(before, _changes);
    }
}
