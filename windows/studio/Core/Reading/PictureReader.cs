using Screenshot.Studio.Bridging;

namespace Screenshot.Studio.Reading;

public enum ReadOutcome
{
    Found,

    /// <summary>There is no text in the picture, and no code.</summary>
    Nothing,
    Failed,

    /// <summary>Another picture has taken its place meanwhile.</summary>
    Stopped,
}

/// <summary>
/// Knows the text of the picture that a window shows, so that it can be selected right there. Belongs to a single thread.
/// </summary>
public sealed class PictureReader
{
    private CancellationTokenSource _turn = new();
    private Task<ReadOutcome> _work = Task.FromResult(ReadOutcome.Stopped);
    private bool _isLit;

    /// <summary>Something here is not as it was before.</summary>
    public event Action? Changed;

    /// <summary>Null until the picture was read.</summary>
    public PictureWords? Words { get; private set; }

    public bool IsReading { get; private set; }

    /// <summary>Everything but the text is dark, because the user has asked for it. Begins before there is a text.</summary>
    public bool IsLit
    {
        get => _isLit;
        set
        {
            if (_isLit == value) return;
            _isLit = value;
            Changed?.Invoke();
        }
    }

    /// <summary>Another picture, or the same one with other pixels.</summary>
    public void Reset()
    {
        if (Words is null && !IsReading && !_isLit) return;
        var (turn, words) = (_turn, Words);
        // What belongs to the picture before finds out here that it comes too late.
        _turn = new CancellationTokenSource();
        (Words, IsReading, _isLit) = (null, false, false);
        Changed?.Invoke();
        turn.Cancel();
        // By now nobody shows it any more.
        words?.Dispose();
    }

    /// <summary>Reads the picture, unless that was done already or somebody else is about to.</summary>
    public Task<ReadOutcome> Read(Func<CancellationToken, Task<PictureWords>> read)
    {
        if (Words is { } known) return Task.FromResult(OutcomeOf(known));
        if (IsReading) return _work;
        IsReading = true;
        Changed?.Invoke();
        return _work = Finish(read, _turn);
    }

    private async Task<ReadOutcome> Finish(Func<CancellationToken, Task<PictureWords>> read, CancellationTokenSource turn)
    {
        PictureWords? words = null;
        try
        {
            words = await read(turn.Token);
        }
        catch (Exception error) when (error is OperationCanceledException or BridgeException)
        {
            // Nobody waits for it any more, or there is none.
        }
        finally
        {
            if (turn == _turn) IsReading = false;
        }
        if (turn != _turn)
        {
            words?.Dispose();
            return ReadOutcome.Stopped;
        }
        Words = words;
        Changed?.Invoke();
        return words is null ? ReadOutcome.Failed : OutcomeOf(words);
    }

    private static ReadOutcome OutcomeOf(PictureWords words) => words.Everything.Length > 0 ? ReadOutcome.Found : ReadOutcome.Nothing;
}
