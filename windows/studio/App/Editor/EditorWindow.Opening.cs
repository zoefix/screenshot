using System.Diagnostics;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Windows.UI.ViewManagement;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>Opens the capture, and lets go of it when the window closes. By then everything that was done is written.</summary>
internal sealed partial class EditorWindow
{
    /// <summary>Most captures are there before anybody could see that there is something to wait for.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);

    /// <summary>When the graphics card is gone again after less than that, opening the capture once more does not help.</summary>
    private static readonly TimeSpan s_seldom = TimeSpan.FromSeconds(10);

    private readonly DispatcherQueue _queue = DispatcherQueue.GetForCurrentThread();
    private readonly UISettings _system = new();
    private EditorEngine? _engine;
    private EditorModel? _model;

    /// <summary>How many times as many pixels the finished image gets. Stays the same when the capture has to be opened again.</summary>
    private double _scale = 1;

    /// <summary>Goes up whenever the capture is opened or let go. What comes back for an older number is not wanted any more.</summary>
    private int _turn;
    private long? _lost;
    private bool _hasFailed;
    private bool _isClosed;

    /// <summary>Null as long as there is no image.</summary>
    internal EditorModel? Model => _model;

    private void Connect()
    {
        ConnectActions();
        ConnectReading();
        _canvas.Lost += OnLost;
        Texts.Changed += Speak;
        _desk.Preferences.Changed += OnPreferenceChanged;
        _system.ColorValuesChanged += OnColorsChanged;
        Closed += (_, _) =>
        {
            _isClosed = true;
            Texts.Changed -= Speak;
            _desk.Preferences.Changed -= OnPreferenceChanged;
            _system.ColorValuesChanged -= OnColorsChanged;
            // Writing takes a moment, and nobody has to watch that.
            AppWindow.Hide();
            End();
        };
    }

    private async void Open()
    {
        using var busy = PictureLoader.Expect();
        var turn = ++_turn;
        WaitVisibly(turn);
        EditorEngine? engine = null;
        try
        {
            var (store, folder, styles) = (_desk.Captures, _desk.About.History, _desk.Preferences.Get(Key.EditorMarkStyles));
            (_entry, engine) = await Task.Run(() => (store.Entry(_capture), EditorEngine.Open(folder, _capture, styles)));
            if (turn == _turn && engine is not null && _entry is { } entry)
            {
                Begin(engine, entry);
                return;
            }
        }
        // Then there is no image.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        var isWanted = turn == _turn;
        if (isWanted) End();
        engine?.Dispose();
        if (isWanted) Fail();
    }

    private void Begin(EditorEngine engine, CaptureEntry entry)
    {
        _ring.Visibility = Visibility.Collapsed;
        _engine = engine;
        _model = new EditorModel(engine, _desk.Preferences, _desk.About, entry.Style, Accent()) { Scale = _scale };
        _words = new EditorText(_model, token => _desk.Reader.Read(_capture, token));
        _words.Reader.Changed += ShowReading;
        _model.Changed += Show;
        Introduce();
        Fit(_root.ActualWidth);
        _canvas.Open(engine, _model, _words);
        _canvas.TakeKeyboard();
    }

    /// <summary>Waits until everything is written, and gives everything back.</summary>
    private void End()
    {
        _turn++;
        _rest.Stop();
        _canvas.Close();
        _look?.Leave();
        (_look, _side.Child) = (null, null);
        // Nobody sees the text any more, so it can go.
        _words?.Close();
        if (_model is { } model)
        {
            _scale = model.Scale;
            model.Changed -= Show;
            model.Close();
        }
        _engine?.Dispose();
        (_engine, _model, _words) = (null, null, null);
    }

    private void Fail()
    {
        _ring.Visibility = Visibility.Collapsed;
        _hasFailed = true;
        Introduce();
        Fit(_root.ActualWidth);
        _nothing.First?.Focus(FocusState.Programmatic);
    }

    private async void WaitVisibly(int turn)
    {
        await Task.Delay(s_patience);
        if (turn == _turn && _model is null && !_hasFailed) _ring.Visibility = Visibility.Visible;
    }

    /// <summary>This happens when Windows gets another driver, or when the computer has slept.</summary>
    private void OnLost()
    {
        var isSeldom = _lost is not { } before || Stopwatch.GetElapsedTime(before) > s_seldom;
        _lost = Stopwatch.GetTimestamp();
        End();
        if (isSeldom) Open();
        else Fail();
    }

    private void OnPreferenceChanged(string name)
    {
        // Many of them may change in a moment, and they count with the next frame.
        if (_model?.Follow(name) == true) _canvas.Invalidate();
    }

    /// <summary>Windows says so on another thread.</summary>
    private void OnColorsChanged(UISettings sender, object args) =>
        _queue.TryEnqueue(() => _model?.Ask(EditorRequest.Accent(Accent())));

    private int Accent() => MarkColors.Of(_system.GetColorValue(UIColorType.Accent));

    // For the pictures that the program takes of itself

    /// <summary>As when the window has just opened, whatever has become of the capture.</summary>
    internal void Reset()
    {
        Forget();
        (_showsLook, _isPeeking, _notice.IsOpen, _scale) = (true, false, false, 1);
        Open();
    }

    /// <summary>As long as nobody knows what the capture looks like.</summary>
    internal void Forget()
    {
        End();
        _hasFailed = false;
        _ring.Visibility = Visibility.Collapsed;
        _status.Hide();
        _nothing.Hide();
        Show();
        Fit(_root.ActualWidth);
    }

    /// <summary>It is being opened, and that takes long.</summary>
    internal void ShowWaiting()
    {
        Forget();
        _ring.Visibility = Visibility.Visible;
    }

    internal void ShowFailure()
    {
        Forget();
        Fail();
    }
}
