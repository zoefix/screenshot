using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Reading;
using Windows.Foundation;

namespace Screenshot.Studio.History;

/// <summary>The text in a large capture, which can be selected right there.</summary>
internal sealed partial class CaptureViewer
{
    /// <summary>Whoever looks at a picture for longer than that may want to have something of its text.</summary>
    private static readonly TimeSpan s_glance = TimeSpan.FromMilliseconds(500);
    private static readonly TimeSpan s_frame = TimeSpan.FromMilliseconds(16);

    /// <summary>The corners of a window that an image brings along, in points.</summary>
    private const double WindowCorners = 8;

    private readonly PictureReader _reader = new();
    private readonly PictureTextLayer _text = new();
    private readonly DispatcherQueueTimer _rest = DispatcherQueue.GetForCurrentThread().CreateTimer();

    /// <summary>Scrolls while somebody selects beyond the edge.</summary>
    private DispatcherQueueTimer? _roller;
    private Point _pulled;

    /// <summary>The image without the look around it, in pixels. Its place in the finished one is in points.</summary>
    private (int Width, int Height, double Radius, Box Place) _inside;

    /// <summary>Something was copied, or there was nothing to copy. Gets the key of a text.</summary>
    public event Action<string>? Told;

    /// <summary>Everything about the text. For pictures of the windows.</summary>
    internal PictureTextLayer Text => _text;

    /// <summary>Copies all of the text and lights it up, or gives the picture its light back.</summary>
    public async Task Read()
    {
        if (Entry is not { } entry) return;
        if (_reader.IsLit)
        {
            _reader.IsLit = false;
            return;
        }
        _reader.IsLit = true;
        var outcome = await Find(entry);
        // Somebody looks at another one by now, or does not want to know any more.
        if (outcome == ReadOutcome.Stopped || !_reader.IsLit) return;
        if (outcome == ReadOutcome.Found)
        {
            if (_reader.Words is { } words) await CopyText(words.Everything);
            return;
        }
        _reader.IsLit = false;
        Told?.Invoke(outcome == ReadOutcome.Failed ? "read.failed" : "read.nothing");
    }

    private void ListenToText()
    {
        (_rest.Interval, _rest.IsRepeating) = (s_glance, false);
        _rest.Tick += async (_, _) =>
        {
            if (Entry is { } entry) await Find(entry);
        };
        _reader.Changed += ShowText;
        _text.Copied += async text => await CopyText(text);
        _text.Touched += () => _reader.IsLit = false;
        _text.Pulled += Pull;
    }

    /// <summary>The picture is there. A long one takes seconds to read, so that waits until somebody asks for it.</summary>
    private void Rest()
    {
        _rest.Stop();
        if (Entry is { } entry && entry.Kind != CaptureKind.Long && _reader.Words is null) _rest.Start();
    }

    /// <summary>Another picture, or the same one with other pixels.</summary>
    private void ForgetText()
    {
        _rest.Stop();
        _roller?.Stop();
        // Nobody can have the keyboard there without a text, and the keys go on moving from picture to picture.
        var how = _text.FocusState;
        if (how != FocusState.Unfocused) _scroller.Focus(how);
        _reader.Reset();
    }

    private async Task<ReadOutcome> Find(CaptureEntry entry)
    {
        try
        {
            return await _reader.Read(token => _desk.Reader.Read(entry.Id, token));
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            return ReadOutcome.Failed;
        }
    }

    private async Task CopyText(string text)
    {
        var isCopied = await _desk.CopyText(text);
        Told?.Invoke(isCopied ? "read.copied" : "studio.problem.unknown");
    }

    private void ShowText()
    {
        _text.IsWaiting = _reader is { IsReading: true, IsLit: true };
        _text.Show(_reader.Words);
        _text.IsLit = _reader is { IsLit: true, Words: not null };
        ShowReading(_reader.IsLit);
    }

    /// <summary>What is known about the place of the image, as soon as the files are.</summary>
    private void Locate(CaptureEntry entry, CaptureFiles files)
    {
        var look = OutputLook.Of(StyleSettings.Of(_desk.Preferences), entry.Style);
        var place = PicturePlan.PlaceOf(entry, files.Width, files.Height, look);
        var radius = entry.IsShaped ? WindowCorners : look.CornerRadiusFor(place.Width, place.Height);
        _inside = (files.Width, files.Height, radius * entry.Scale, place);
    }

    /// <summary>The finished image has this size now. The layer with the text always has the same.</summary>
    private void ArrangeText(double wide, double high)
    {
        (_text.Width, _text.Height) = (wide, high);
        if (_plan is not { } plan) return;
        var (across, down, place) = (wide / plan.Width, high / plan.Height, _inside.Place);
        var shown = new Rect(place.Left * across, place.Top * down, place.Width * across, place.Height * down);
        _text.Lie(_inside.Width, _inside.Height, shown, _inside.Radius);
    }

    // Beyond the edge

    private void Pull(PointerRoutedEventArgs args)
    {
        _pulled = args.GetCurrentPoint(_scroller).Position;
        if (Beyond() == default)
        {
            _roller?.Stop();
            return;
        }
        if (_roller is null)
        {
            _roller = DispatcherQueue.CreateTimer();
            _roller.Interval = s_frame;
            _roller.Tick += (_, _) => Roll();
        }
        if (!_roller.IsRunning) _roller.Start();
    }

    /// <summary>How far the pointer is outside of what can be seen.</summary>
    private (double Across, double Down) Beyond()
    {
        return (
            Outside(_pulled.X, _scroller.ViewportWidth, _scroller.ScrollableWidth),
            Outside(_pulled.Y, _scroller.ViewportHeight, _scroller.ScrollableHeight));

        // Nothing moves where all of it can be seen already.
        static double Outside(double at, double length, double rest) => rest <= 0 ? 0 : Math.Min(at, 0) + Math.Max(at - length, 0);
    }

    /// <summary>The further the pointer is outside, the faster.</summary>
    private void Roll()
    {
        var (across, down) = Beyond();
        if (!_text.IsDragging || (across, down) == default)
        {
            _roller?.Stop();
            return;
        }
        var (aside, below) = (Math.Clamp(across * 0.2, -40, 40), Math.Clamp(down * 0.2, -40, 40));
        _scroller.ChangeView(_scroller.HorizontalOffset + aside, _scroller.VerticalOffset + below, null, disableAnimation: true);
        // The pointer stays where it is, and the picture moves below it.
        _text.DragTo(_scroller.TransformToVisual(_text).TransformPoint(_pulled));
    }
}
