using Screenshot.Studio.Messages;

namespace Screenshot.Studio.History;

/// <summary>What came of something that the other program was asked to do with captures.</summary>
/// <param name="Problem">The key of a text. Null when everything went well.</param>
public sealed record JobResult(IReadOnlyList<string> Files, string? Problem);

/// <summary>
/// Asks the program that stays open to make something of captures. One thing after the other: each may take up as much memory as several
/// screens, and when something goes wrong the answer does not say what it is about.
/// </summary>
/// <param name="patience">After this time nobody waits for an answer any more.</param>
public sealed class CaptureJobs(Action<FromStudio> send, TimeSpan patience)
{
    /// <summary>These are about something else: a picture that was dropped, or a backdrop.</summary>
    private static readonly string[] s_others = ["open.failed", "history.open.failed", "backdrop.failed"];

    private readonly SemaphoreSlim _turns = new(1);
    private (FromStudio.Use Order, TaskCompletionSource<JobResult> Answer)? _current;

    /// <summary>With as many pixels as there are.</summary>
    public Task<JobResult> Run(IReadOnlyList<string> captures, CaptureAction action, CancellationToken token = default) =>
        Run(new FromStudio.Use(captures, action), token);

    /// <summary>Ends when it is done. What was not begun yet can still be cancelled.</summary>
    public async Task<JobResult> Run(FromStudio.Use order, CancellationToken token = default)
    {
        await _turns.WaitAsync(token);
        try
        {
            var answer = new TaskCompletionSource<JobResult>(TaskCreationOptions.RunContinuationsAsynchronously);
            _current = (order, answer);
            send(order);
            return await answer.Task.WaitAsync(patience, CancellationToken.None);
        }
        catch (TimeoutException)
        {
            return new JobResult([], "history.failed.image.note");
        }
        finally
        {
            _current = null;
            _turns.Release();
        }
    }

    public void Take(ToStudio.Used used)
    {
        if (_current is not { } current || used.Action != current.Order.Action) return;
        // A late answer, for which nobody has waited any more.
        if (!used.Captures.SequenceEqual(current.Order.Captures)) return;
        current.Answer.TrySetResult(new JobResult(used.Files, null));
    }

    /// <returns>Whether it was about one of these jobs.</returns>
    public bool Take(ToStudio.Problem problem) =>
        _current is { } current && !s_others.Contains(problem.Text) && current.Answer.TrySetResult(new JobResult([], problem.Text));
}
