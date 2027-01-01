using Microsoft.UI.Dispatching;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Guide;
using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Settings;
using Screenshot.Studio.Updating;

namespace Screenshot.Studio.Shell;

/// <summary>
/// Opens the windows, of which there is one of each kind at most, except for the editor, which there can be for each capture. Notices when
/// all of them are gone.
/// </summary>
internal sealed class WindowKeeper
{
    /// <summary>The user may only have closed one window to open another one.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromSeconds(1.5);

    private readonly Desk _desk;
    private readonly Dictionary<(WindowKind Kind, string? Capture), IStudioWindow> _windows = [];
    private readonly DispatcherQueueTimer _clock;

    public WindowKeeper(Desk desk)
    {
        _desk = desk;
        _clock = DispatcherQueue.GetForCurrentThread().CreateTimer();
        (_clock.IsRepeating, _clock.Interval) = (false, s_patience);
        _clock.Tick += (_, _) =>
        {
            if (_windows.Count == 0) Idle?.Invoke();
        };
        desk.Wanted += (kind, capture) => Show(kind, null, capture);
        desk.Deleted += captures =>
        {
            foreach (var capture in captures) Close(WindowKind.Editor, capture);
        };
        // The other program may have changed its mind after it has started this one.
        _clock.Start();
    }

    /// <summary>Nobody has needed a window for a while.</summary>
    public event Action? Idle;

    /// <summary>Shows a window, or brings it to the front if it is there already.</summary>
    /// <param name="pane">A page of the settings. Without one they stay where they are.</param>
    /// <param name="capture">The one that the editor opens. Without one there is nothing to edit.</param>
    public void Show(WindowKind kind, Pane? pane, string? capture)
    {
        _clock.Stop();
        try
        {
            if (kind == WindowKind.Editor && !HistoryChange.IsId(capture)) return;
            var key = (kind, kind == WindowKind.Editor ? capture : null);
            if (_windows.TryGetValue(key, out var window))
            {
                if (window is SettingsWindow settings && pane is { } wanted) settings.Open(wanted);
            }
            else
            {
                _windows[key] = window = Make(kind, pane, capture);
                window.Frame.Closed += () =>
                {
                    _windows.Remove(key);
                    if (_windows.Count == 0) _clock.Start();
                };
            }
            window.Frame.ComeToFront();
        }
        finally
        {
            // A window that cannot be made must not leave a program behind that nobody sees.
            if (_windows.Count == 0) _clock.Start();
        }
    }

    public void CloseAll()
    {
        // A list, because each one leaves the dictionary meanwhile.
        foreach (var window in _windows.Values.ToList()) window.Frame.Window.Close();
    }

    private void Close(WindowKind kind, string capture)
    {
        if (_windows.TryGetValue((kind, capture), out var window)) window.Frame.Window.Close();
    }

    private IStudioWindow Make(WindowKind kind, Pane? pane, string? capture) => kind switch
    {
        WindowKind.Guide => new GuideWindow(_desk),
        WindowKind.Update => new UpdateWindow(_desk),
        WindowKind.History => new HistoryWindow(_desk, TimeProvider.System),
        WindowKind.Editor => new EditorWindow(_desk, capture!),
        _ => new SettingsWindow(_desk, pane ?? Pane.General),
    };
}
