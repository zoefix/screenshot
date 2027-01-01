using System.Collections.Concurrent;

namespace Screenshot.Studio.Tests;

/// <summary>Lets everything after an await happen on the same thread, as in a window.</summary>
internal sealed class OneThread : SynchronizationContext
{
    private readonly BlockingCollection<(SendOrPostCallback Work, object? State)> _queue = [];
    private bool _isDone;

    public static void Run(Func<Task> work)
    {
        var (before, context) = (Current, new OneThread());
        SetSynchronizationContext(context);
        try
        {
            var task = work();
            task.ContinueWith(_ => context.Post(_ => context._isDone = true, null), TaskScheduler.Default);
            while (!context._isDone)
            {
                var (next, state) = context._queue.Take();
                next(state);
            }
            task.GetAwaiter().GetResult();
        }
        finally
        {
            SetSynchronizationContext(before);
        }
    }

    public override void Post(SendOrPostCallback d, object? state) => _queue.Add((d, state));
}
