using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Editor;

/// <summary>
/// One capture that somebody works on: everything that the window does goes through here, and everything that it shows comes from here.
/// Belongs to the thread of the window.
/// </summary>
public sealed partial class EditorModel
{
    private readonly IEditorEngine _engine;
    private readonly PreferenceModel _preferences;
    private readonly ToStudio.About _about;
    private string _letters = "";
    private string _styles;
    private double _scale = 1;

    /// <summary>The settings say something else about the look than the engine knows.</summary>
    private bool _isLookOld;
    private bool _isClosed;

    /// <param name="style">That of this image. The settings may have another one for new ones.</param>
    /// <param name="accent"><c>0xRRGGBB</c></param>
    public EditorModel(IEditorEngine engine, PreferenceModel preferences, ToStudio.About about, OutputStyle style, int accent)
    {
        (_engine, _preferences, _about, Style) = (engine, preferences, about, style);
        _styles = preferences.Get(Key.EditorMarkStyles);
        engine.Ask(EditorRequest.Accent(accent));
        State = TakeLook();
    }

    /// <summary>Everything may be different now, and has to be shown anew.</summary>
    public event Action? Changed;

    /// <summary>How many times as many pixels the finished image can have in both directions.</summary>
    public static IReadOnlyList<double> Scales { get; } = [1, 0.75, 0.5, 0.25];

    public EditorState State { get; private set; }

    /// <summary>What lies around the finished image.</summary>
    public OutputStyle Style { get; private set; }

    /// <summary>One of <see cref="Scales"/>. Counts for copies and for files, and nobody keeps it.</summary>
    public double Scale
    {
        get => _scale;
        set
        {
            if (value == _scale) return;
            _scale = value;
            Changed?.Invoke();
        }
    }

    /// <summary>How many pixels the finished image is going to have, without its look.</summary>
    public (int Width, int Height) Pixels => (Scaled(State.Width), Scaled(State.Height));

    /// <summary>The next click takes a color from the image.</summary>
    public bool IsPicking { get; private set; }

    /// <summary>Something follows the pointer, and is not finished yet.</summary>
    public bool IsPressed { get; private set; }

    /// <summary>How large the canvas is.</summary>
    public (double Width, double Height) Room { get; set; }

    public bool IsCropping => State.Crop is not null;

    public bool IsTyping => State.Typing is not null;

    /// <summary>There is something to take a color for.</summary>
    public bool CanPick => State.Color is not null && !IsCropping;

    /// <summary>The engine goes, and whatever comes too late for it does nothing.</summary>
    public void Close()
    {
        EndTyping();
        Refresh();
        // There may be room on the disk by now.
        if (State.IsUnsaved) Ask(EditorRequest.State);
        _isClosed = true;
    }

    // What the window asks for

    public void Ask(EditorRequest request)
    {
        if (_isClosed) return;
        // Whoever goes on with something else has finished the text.
        if (IsTyping && !request.KeepsTyping) Take(EditorRequest.EndTyping(_letters));
        Take(request);
        if (request == EditorRequest.Release) IsPressed = false;
        Changed?.Invoke();
    }

    /// <summary>The letters that are in the field now.</summary>
    public void Type(string letters)
    {
        if (!IsTyping || letters == _letters) return;
        _letters = letters;
        Ask(EditorRequest.Type(letters));
    }

    public void EndTyping()
    {
        if (IsTyping) Ask(EditorRequest.EndTyping(_letters));
    }

    /// <summary>A button goes down on the canvas.</summary>
    /// <returns>Whether something follows the pointer from now on.</returns>
    public bool Press(double x, double y, int clicks)
    {
        if (IsTyping)
        {
            EndTyping();
            return false;
        }
        if (IsPicking)
        {
            IsPicking = false;
            Ask(EditorRequest.Pick(x, y));
            return false;
        }
        Ask(EditorRequest.Press(x, y, clicks));
        // A second click on a text opens it at once.
        return IsPressed = !IsTyping && !_isClosed;
    }

    /// <param name="way">Where the pointer has been since the last time. The newest place comes last.</param>
    public void Drag(IEnumerable<(double X, double Y)> way, bool keepsShape, bool isCentered)
    {
        if (_isClosed) return;
        foreach (var (x, y) in way) Take(EditorRequest.Drag(x, y, keepsShape, isCentered));
        Changed?.Invoke();
    }

    /// <summary>What the pointer looks like at a place. Nothing is to be shown anew because of that.</summary>
    public string? PointerAt(double x, double y)
    {
        if (_isClosed) return null;
        if (IsPicking) return "cross";
        var wasUnsaved = State.IsUnsaved;
        Take(EditorRequest.Point(x, y));
        // Writing takes a moment, so this may be the first time that somebody hears of it.
        if (State.IsUnsaved != wasUnsaved) Changed?.Invoke();
        return State.Pointer;
    }

    /// <summary>No tool is chosen any more, and no mark is selected.</summary>
    public void PutAway()
    {
        // The same tool once more puts it away.
        if (State.Tool is { } tool) Ask(EditorRequest.Tool(tool));
        else if (State.HasSelection || IsTyping) Ask(EditorRequest.Deselect);
    }

    public void TogglePicking()
    {
        IsPicking = !IsPicking && CanPick;
        Changed?.Invoke();
    }

    // What is in the files

    /// <summary>Waits until everything that was done is written. Other programs only know what is in the files.</summary>
    /// <returns>False when it was not written. Then nobody may hand on the image, because what was covered last may be missing.</returns>
    public async Task<bool> Keep()
    {
        EndTyping();
        Refresh();
        var isKept = await Task.Run(_engine.Finish);
        if (_isClosed || isKept != State.IsUnsaved) return isKept;
        State = State with { IsUnsaved = !isKept };
        Changed?.Invoke();
        return isKept;
    }

    /// <summary>Tries once more to write what could not be written.</summary>
    public Task<bool> Retry()
    {
        Ask(EditorRequest.State);
        return Keep();
    }

    // How it looks

    public void Choose(OutputStyle style)
    {
        if (style == Style) return;
        (Style, _isLookOld) = (style, true);
        Refresh();
    }

    /// <summary>A setting has changed, which may be one of many in a moment.</summary>
    /// <returns>Whether <see cref="Refresh"/> has something to do.</returns>
    public bool Follow(string setting) => _isLookOld |= IsAboutLooks(setting);

    /// <summary>Lets the engine know about the settings.</summary>
    public void Refresh()
    {
        if (!_isLookOld || _isClosed) return;
        State = TakeLook();
        Changed?.Invoke();
    }

    // Looking closer

    public void Fit() => Ask(EditorRequest.View(null, 0, 0));

    /// <summary>What lies in the middle stays there.</summary>
    public void ZoomTo(double zoom) => ZoomTo(zoom, Room.Width / 2, Room.Height / 2, isSettled: true);

    /// <param name="isSettled">There is not more of the same to follow.</param>
    public void ZoomTo(double zoom, double x, double y, bool isSettled) =>
        Ask(EditorRequest.Zoom(EditorZoom.Clamped(zoom), x, y, isSettled));

    /// <summary>Whoever has zoomed has finished with that, and now everything may be as sharp as it can be.</summary>
    public void Settle() => ScrollTo(State.Offset);

    public void ScrollTo((double X, double Y) offset) =>
        Ask(EditorRequest.View(State.IsFitted ? null : State.Zoom, offset.X, offset.Y));

    /// <summary>The nearest place that can be scrolled to.</summary>
    public (double X, double Y) Within((double X, double Y) offset) => (
        Math.Clamp(offset.X, 0, Math.Max(State.Extent.Width - Room.Width, 0)),
        Math.Clamp(offset.Y, 0, Math.Max(State.Extent.Height - Room.Height, 0)));

    /// <summary>Scrolls no further than it takes until a place can be seen, and until no tools lie on it.</summary>
    public void Reveal(EditorSpot place)
    {
        const double edge = 24, tools = 132;
        var across = Beyond(place.X, place.Width, Room.Width - edge);
        var down = Beyond(place.Y, place.Height, Room.Height - tools);
        var to = Within((State.Offset.X + across, State.Offset.Y + down));
        if (to != State.Offset) ScrollTo(to);

        // Where there is not room for all of it, the beginning counts.
        static double Beyond(double start, double length, double end) =>
            start < edge || length > end - edge ? start - edge : Math.Max(start + length - end, 0);
    }

    // The engine

    private void Take(EditorRequest request)
    {
        var wasTyping = IsTyping;
        State = _engine.Ask(request);
        if (!CanPick) IsPicking = false;
        if (State.Typing is { } typing && !wasTyping) _letters = typing.Text;
        if (!request.ChangesStyles) return;
        // Only whoever knows the letters can say how much room they take in another size.
        if (IsTyping) State = _engine.Ask(EditorRequest.Type(_letters));
        // The next capture begins with the same tools.
        var styles = _engine.Styles();
        if (styles == _styles) return;
        _styles = styles;
        _preferences.Set(Key.EditorMarkStyles, styles);
    }

    /// <summary>As the other program counts, which makes the image.</summary>
    private int Scaled(int pixels) => Math.Max((int)Math.Round(pixels * _scale, MidpointRounding.AwayFromZero), 1);

    private EditorState TakeLook()
    {
        _isLookOld = false;
        var settings = Key.All.Where(setting => IsAboutLooks(setting.Name)).ToDictionary(setting => setting.Name, _preferences.Raw);
        return _engine.Ask(EditorRequest.Look(settings, Style, _about.Backdrops, _about.Wallpaper));
    }

    /// <summary>The preview that the history keeps is made with all of them.</summary>
    private static bool IsAboutLooks(string setting) => setting != Key.Presets.Name
        && (setting.StartsWith("style.", StringComparison.Ordinal) || setting.StartsWith("output.", StringComparison.Ordinal));
}
