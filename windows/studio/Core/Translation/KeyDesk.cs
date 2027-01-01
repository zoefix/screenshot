using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Translation;

/// <param name="IsKept">There is a key for the address now.</param>
/// <param name="Check">Only after <see cref="KeyAction.Check"/>.</param>
public sealed record KeyAnswer(bool IsKept, ModelCheck? Check = null);

/// <summary>Looks after the keys of services, and tries whether they are right.</summary>
public interface IKeyDesk
{
    /// <summary>Null when nobody has an answer.</summary>
    /// <exception cref="OperationCanceledException">Nobody waits for it any more.</exception>
    Task<KeyAnswer?> Ask(KeyAction action, ModelAccess access, CancellationToken token);
}

/// <summary>Has the program that stays open do it. This one gets neither to the keys nor to the network.</summary>
/// <param name="patience">
/// After this time nobody waits for an answer any more. A check takes as long as the service does, and the other program sees to it that it
/// comes to an end.
/// </param>
public sealed class KeyDesk(Action<FromStudio> send, TimeSpan patience) : IKeyDesk
{
    /// <summary>Different for every question, whoever asks it. An answer that comes late is about none of the newer ones.</summary>
    private static uint s_last;

    private readonly Dictionary<uint, TaskCompletionSource<KeyAnswer>> _waiting = [];

    public async Task<KeyAnswer?> Ask(KeyAction action, ModelAccess access, CancellationToken token)
    {
        var number = Interlocked.Increment(ref s_last);
        var answer = new TaskCompletionSource<KeyAnswer>(TaskCreationOptions.RunContinuationsAsynchronously);
        _waiting[number] = answer;
        try
        {
            send(new FromStudio.ModelKey(number, action, access));
            return await answer.Task.WaitAsync(action == KeyAction.Check ? Timeout.InfiniteTimeSpan : patience, token);
        }
        catch (TimeoutException)
        {
            return null;
        }
        finally
        {
            _waiting.Remove(number);
        }
    }

    public void Take(ToStudio.ModelKey answer)
    {
        if (_waiting.TryGetValue(answer.Id, out var waiting)) waiting.TrySetResult(new KeyAnswer(answer.IsKept, answer.Check));
    }
}

/// <summary>Finds out which assistants there are. Each of them is started for a moment, so this takes a few seconds.</summary>
/// <param name="patience">After this time nobody waits for an answer any more.</param>
public sealed class AssistantDesk(Action<FromStudio> send, TimeSpan patience)
{
    private TaskCompletionSource<IReadOnlyList<AssistantReport>> _answer = New();

    /// <summary>Nothing when nobody has an answer.</summary>
    public async Task<IReadOnlyList<AssistantReport>> Look(CancellationToken token)
    {
        send(new FromStudio.LookAtAssistants());
        try
        {
            return await _answer.Task.WaitAsync(patience, token);
        }
        catch (TimeoutException)
        {
            return [];
        }
    }

    public void Take(ToStudio.Assistants answer)
    {
        var waiting = _answer;
        // Whoever asks from now on wants to know how it is then.
        _answer = New();
        waiting.TrySetResult(answer.Reports);
    }

    private static TaskCompletionSource<IReadOnlyList<AssistantReport>> New() => new(TaskCreationOptions.RunContinuationsAsynchronously);
}
