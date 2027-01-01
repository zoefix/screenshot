using Microsoft.UI.Dispatching;
using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.History;

/// <summary>Tells which captures change, whoever changes them: the other program, the editor or a cleaning.</summary>
internal sealed partial class HistoryWatcher : IDisposable
{
    /// <summary>One capture means several changes in a row.</summary>
    private static readonly TimeSpan s_rest = TimeSpan.FromMilliseconds(120);

    private readonly string _root;
    private readonly Action<HistoryChange> _tell;
    private readonly FileSystemWatcher? _system;
    private readonly DispatcherQueue _queue = DispatcherQueue.GetForCurrentThread();
    private readonly DispatcherQueueTimer _clock;
    private readonly Lock _lock = new();
    private HashSet<string> _changed = [];

    /// <summary>The system has lost track, so everything may have changed.</summary>
    private bool _isLost;

    /// <param name="root">The folder of the history. It may not be there yet.</param>
    /// <param name="tell">Is called on this thread.</param>
    public HistoryWatcher(string root, Action<HistoryChange> tell)
    {
        (_root, _tell) = (root, tell);
        _clock = _queue.CreateTimer();
        (_clock.Interval, _clock.IsRepeating) = (s_rest, false);
        _clock.Tick += (_, _) => Tell();
        try
        {
            // Nobody can watch a folder that is not there.
            Directory.CreateDirectory(root);
            _system = new FileSystemWatcher(root)
            {
                IncludeSubdirectories = true, InternalBufferSize = 1 << 16,
                NotifyFilter = NotifyFilters.DirectoryName | NotifyFilters.FileName | NotifyFilters.LastWrite,
            };
            _system.Created += (_, args) => Note(args.FullPath);
            _system.Changed += (_, args) => Note(args.FullPath);
            _system.Deleted += (_, args) => Note(args.FullPath);
            _system.Renamed += (_, args) => Note(args.FullPath, args.OldFullPath);
            _system.Error += (_, _) => Lose();
            _system.EnableRaisingEvents = true;
        }
        // Without it the window shows what there was when it was opened.
        catch (Exception error) when (error is IOException or ArgumentException or UnauthorizedAccessException)
        {
            Trouble.Note(error);
        }
    }

    public void Dispose()
    {
        _system?.Dispose();
        _clock.Stop();
    }

    private void Note(params ReadOnlySpan<string?> paths)
    {
        var isNews = false;
        lock (_lock)
        {
            foreach (var path in paths)
            {
                if (HistoryChange.IdIn(_root, path) is { } id) isNews |= _changed.Add(id);
            }
        }
        if (isNews) Wake();
    }

    private void Lose()
    {
        lock (_lock) _isLost = true;
        Wake();
    }

    private void Wake() => _queue.TryEnqueue(() =>
    {
        if (!_clock.IsRunning) _clock.Start();
    });

    private void Tell()
    {
        HistoryChange change;
        lock (_lock)
        {
            change = _isLost ? HistoryChange.Everything : new HistoryChange(_changed);
            _changed = [];
            _isLost = false;
        }
        _tell(change);
    }
}
