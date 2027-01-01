using Microsoft.UI.Xaml;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Reading;
using Windows.Foundation;
using Windows.System;

namespace Screenshot.Studio.Editor;

/// <summary>
/// The text that is in the image, which can be selected right there as long as nobody draws on it. Marks come first wherever they lie on
/// it, and everywhere else the pointer is about them as well.
/// </summary>
internal sealed partial class EditorCanvas
{
    private readonly PictureTextLayer _text = new() { Visibility = Visibility.Collapsed };
    private EditorText? _words;

    /// <summary>Somebody wants to have a part of the text on the clipboard.</summary>
    public event Action<string>? Copied;

    /// <summary>How round the corners of the image are, in its pixels.</summary>
    public Func<double>? Corners { get; set; }

    /// <summary>A key goes down somewhere in the window.</summary>
    /// <returns>False when it means nothing to the text.</returns>
    public bool PressText(VirtualKey key, Modifiers held) => _words is { IsWithinReach: true } && _text.Press(key, held);

    private void ListenToText()
    {
        _text.IsTaken = at => _model?.PointerAt(at.X, at.Y) is not (null or "plain");
        _text.Bring = place => _model?.Reveal(new EditorSpot(place.X, place.Y, place.Width, place.Height));
        _text.Copied += text => Copied?.Invoke(text);
        _text.Touched += () =>
        {
            if (_words is { } words) words.Reader.IsLit = false;
            // From now on the keys are about the text, and not about a mark.
            _model?.PutAway();
        };
        _text.Pulled += args =>
        {
            _at = args.GetCurrentPoint(this).Position;
            Run();
        };
    }

    /// <summary>The layer is as large as the canvas, and the image lies on both of them in the same way.</summary>
    private void PlaceText(EditorState state)
    {
        if (_words is not { IsWithinReach: true }) return;
        var (x, y, width, height) = state.Content;
        _text.Lie(state.Width, state.Height, new Rect(x, y, width, height), Corners?.Invoke() ?? 0);
    }

    private void ShowText()
    {
        var reader = _words is { IsWithinReach: true } words ? words.Reader : null;
        // Nobody can have the keyboard there without a text.
        if (reader?.Words is null && _text.FocusState != FocusState.Unfocused) TakeKeyboard();
        if (reader is null) _text.Forget();
        _text.Visibility = reader is null ? Visibility.Collapsed : Visibility.Visible;
        _text.IsWaiting = reader is { IsReading: true, IsLit: true };
        _text.Show(reader?.Words);
        _text.IsLit = reader is { IsLit: true, Words: not null };
    }

    /// <summary>Beside the text the image is what it was before.</summary>
    private void LeaveText()
    {
        _text.Forget();
        if (_words is { } words) words.Reader.IsLit = false;
    }
}
