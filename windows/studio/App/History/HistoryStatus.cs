using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>A few words at the bottom of the window: how far something has come, or that it is done. They go away by themselves.</summary>
internal sealed partial class HistoryStatus : Compound
{
    /// <summary>What does not take longer than that needs no words.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);
    private static readonly TimeSpan s_moment = TimeSpan.FromSeconds(1.8);

    /// <summary>When there is something to press, or more to read.</summary>
    private static readonly TimeSpan s_while = TimeSpan.FromSeconds(5);

    private readonly Border _plate = new() { Style = Look("FloatingStyle"), Padding = new Thickness(14, 8, 14, 8) };
    private readonly DispatcherQueueTimer _clock;
    private Action _next = () => { };
    private bool _isWorking;

    public HistoryStatus()
    {
        (HorizontalAlignment, VerticalAlignment) = (HorizontalAlignment.Center, VerticalAlignment.Bottom);
        Margin = new Thickness(16, 16, 16, 24);
        Visibility = Visibility.Collapsed;
        Content = _plate;
        Motion.LetAppear(this);
        _clock = DispatcherQueue.CreateTimer();
        _clock.IsRepeating = false;
        _clock.Tick += (_, _) => _next();
    }

    /// <summary>Something has worked, or there is not much to say about why it has not.</summary>
    /// <param name="files">What came of it, to be shown in the File Explorer.</param>
    /// <param name="isImportant">Everybody should have read it before it goes.</param>
    public void Tell(string text, string glyph, IReadOnlyList<string>? files = null, bool isImportant = false)
    {
        var row = Row(10, Sign(glyph, "ToolSignStyle"), Line(text));
        if (files is { Count: > 0 })
        {
            var show = new HyperlinkButton { Content = T("thumbnail.reveal"), Padding = new Thickness(6, 2, 6, 3) };
            show.Click += (_, _) => Explorer.Reveal(files);
            row.Children.Add(show);
        }
        _isWorking = false;
        Show(row);
        Speaker.Say(_plate, text);
        After(isImportant || files is { Count: > 0 } ? s_while : s_moment, Hide);
    }

    /// <summary>Something has begun that may take a while, and nobody can see what it is.</summary>
    public void Work(string text) => Work(Row(10, Ring(), Line(text)));

    /// <summary>Something has begun that may take a while.</summary>
    /// <param name="total">How many parts it has. Nobody knows how far it has come when it is only one.</param>
    /// <param name="cancel">Null when nobody can stop it.</param>
    public void Work(int done, int total, Action? cancel)
    {
        var ring = Ring();
        if (total > 1) (ring.IsIndeterminate, ring.Maximum, ring.Value) = (false, total, done);
        var row = Row(10, ring);
        if (total > 1)
        {
            var words = Line(FormattableString.Invariant($"{done} / {total}"));
            AutomationProperties.SetName(words, Texts.Of("access.progress", done, total));
            row.Children.Add(words);
        }
        if (cancel is not null)
        {
            var stop = new HyperlinkButton { Content = T("action.cancel"), Padding = new Thickness(6, 2, 6, 3) };
            stop.Click += (_, _) => cancel();
            row.Children.Add(stop);
        }
        Work(row);
    }

    /// <summary>As if somebody had waited long enough already.</summary>
    public void Hurry()
    {
        if (!_clock.IsRunning) return;
        _clock.Stop();
        _next();
    }

    public void Hide()
    {
        _clock.Stop();
        _isWorking = false;
        Visibility = Visibility.Collapsed;
        _plate.Child = null;
    }

    private static ProgressRing Ring()
    {
        var ring = new ProgressRing { Width = 16, Height = 16, MinWidth = 0, MinHeight = 0, IsIndeterminate = true };
        AutomationProperties.SetAccessibilityView(ring, AccessibilityView.Raw);
        return ring;
    }

    private void Work(StackPanel row)
    {
        if (!_isWorking) After(s_patience, () => Show(row));
        else if (_clock.IsRunning) _next = () => Show(row);
        else Show(row);
        _isWorking = true;
    }

    private static TextBlock Line(string text)
    {
        var line = Words(text);
        line.VerticalAlignment = VerticalAlignment.Center;
        return line;
    }

    private void Show(UIElement content)
    {
        _plate.Child = content;
        Visibility = Visibility.Visible;
    }

    private void After(TimeSpan time, Action next)
    {
        _clock.Stop();
        (_next, _clock.Interval) = (next, time);
        _clock.Start();
    }
}
