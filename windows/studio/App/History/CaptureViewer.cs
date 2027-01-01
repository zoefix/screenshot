using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>
/// One capture, as large as the window allows. It can be looked at closer, a long one scrolls, and the arrow keys lead to the next. First
/// it shows the small picture that is there already, and then a finished one that is as sharp as the screen.
/// </summary>
internal sealed partial class CaptureViewer : Compound
{
    /// <summary>Around the picture, in points.</summary>
    private const double Inset = 24;

    /// <summary>Whoever goes through many captures does not want to wait for each of them.</summary>
    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(160);

    /// <summary>While somebody zooms, the picture stays as sharp as it is.</summary>
    private static readonly TimeSpan s_rest = TimeSpan.FromMilliseconds(220);
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);

    private readonly Desk _desk;
    private readonly FinishedFiles _finished;
    private readonly TextBlock _name = Words("", "SubtitleStyle");
    private readonly TextBlock _about = Words("", "ReadingStyle");
    private readonly StackPanel _tools = Row(2);
    private readonly Grid _stage = new();
    private readonly Grid _page = new() { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
    private readonly Grid _frame = new() { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    private readonly Image _picture = new() { Stretch = Stretch.Fill };
    private readonly Border _outline = new() { Style = Look("PictureOutlineStyle") };
    private readonly ScrollViewer _scroller;
    private readonly ProgressRing _ring = new() { Width = 40, Height = 40, Visibility = Visibility.Collapsed };
    private readonly HistoryPlaceholder _failure = new();
    private readonly Button _previous;
    private readonly Button _next;
    private readonly ZoomBar _zoom = new();

    private CancellationTokenSource _loading = new();
    private LoadedPicture? _loaded;
    private PicturePlan? _plan;

    /// <summary>The finished image, as soon as there is one.</summary>
    private string? _file;
    private double _fitting = 1;
    private int _version;

    /// <param name="hasTools">Whether something can be done with the capture from here.</param>
    public CaptureViewer(Desk desk, FinishedFiles finished, bool hasTools)
    {
        (_desk, _finished) = (desk, finished);
        _frame.Children.Add(_picture);
        _frame.Children.Add(_outline);
        _page.Children.Add(_frame);
        _scroller = new ScrollViewer
        {
            Content = _page, ZoomMode = ZoomMode.Enabled, MinZoomFactor = 1, IsTabStop = true, UseSystemFocusVisuals = true,
            FocusVisualMargin = new Thickness(2), BringIntoViewOnFocusChange = false,
            HorizontalScrollMode = ScrollMode.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollMode = ScrollMode.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        };
        _previous = Arrow("\uE76B", HorizontalAlignment.Left, -1);
        _next = Arrow("\uE76C", HorizontalAlignment.Right, 1);
        _failure.IsHitTestVisible = false;
        foreach (var part in new UIElement[] { _scroller, _failure, _ring, _previous, _next, _zoom }) _stage.Children.Add(part);

        var whole = new Grid();
        whole.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        whole.RowDefinitions.Add(new RowDefinition());
        if (hasTools)
        {
            _tools.VerticalAlignment = VerticalAlignment.Center;
            Header = Ends(Column(0, _name, _about), _tools);
            whole.Children.Add(Header);
        }
        whole.Children.Add(_stage);
        Grid.SetRow(_stage, 1);
        Content = whole;

        ListenToEverything();
    }

    /// <summary>Somebody wants to do something with the capture.</summary>
    public event Action<HistoryAction>? Wanted;

    /// <summary>Somebody wants to see what can be done with it. Gets where to show that.</summary>
    public event Action<UIElement, Point>? MenuWanted;

    /// <summary>Somebody wants to see another one, before or after this.</summary>
    public event Action<int>? Stepped;

    /// <summary>Somebody has seen enough of it.</summary>
    public event Action? Left;

    /// <summary>It leaves for another program.</summary>
    public event Action<DragStartingEventArgs>? DragBegun;

    public event Action<DataPackageOperation>? DragEnded;

    public CaptureEntry? Entry { get; private set; }

    /// <summary>What is above the picture, for whoever arranges the window.</summary>
    public FrameworkElement? Header { get; }

    private double Density => XamlRoot?.RasterizationScale ?? 1;

    /// <summary>In the language that it is now.</summary>
    public void Speak()
    {
        _tools.Children.Clear();
        foreach (var action in new[] { HistoryAction.Edit, HistoryAction.Read, HistoryAction.Pin, HistoryAction.Save, HistoryAction.Delete })
        {
            _tools.Children.Add(CaptureButtons.Sign(action, one => Wanted?.Invoke(one)));
        }
        // What most people are here for.
        var copy = CaptureButtons.Sign(HistoryAction.Copy, one => Wanted?.Invoke(one));
        copy.Content = Row(8, Sign(CaptureButtons.Glyph(HistoryAction.Copy), "ToolSignStyle"), new TextBlock { Text = T("action.copy") });
        (copy.Style, copy.Padding, copy.Margin) = (Look("AccentButtonStyle"), new Thickness(12, 6, 14, 6), new Thickness(8, 0, 0, 0));
        _tools.Children.Add(copy);
        Label(_previous, $"{T("history.previous")} (←)");
        Label(_next, $"{T("history.next")} (→)");
        AutomationProperties.SetHelpText(_scroller, T("access.preview.help"));
        AutomationProperties.SetName(_ring, T("history.preview"));
        _zoom.Speak();

        static void Label(Button button, string name)
        {
            AutomationProperties.SetName(button, name);
            ToolTipService.SetToolTip(button, name);
        }
    }

    /// <summary>Shows a capture, or the same one after something has happened to it.</summary>
    /// <param name="version">Another one stands for other pixels under the same identifier.</param>
    public void Show(CaptureEntry entry, int version, HistoryDates dates, bool hasPrevious, bool hasNext)
    {
        var isSame = Entry?.Id == entry.Id;
        var isNew = !isSame || version != _version;
        (Entry, _version) = (entry, version);
        _name.Text = entry.Name(T);
        _about.Text = Measures(entry.Width, entry.Height, dates);
        var spoken = $"{entry.Name(T)}, {dates.Moment(entry.Date)}";
        AutomationProperties.SetName(_scroller, spoken);
        _previous.Visibility = Shown(hasPrevious);
        _next.Visibility = Shown(hasNext);
        if (!isNew) return;
        if (!isSame)
        {
            Clear();
            Speaker.Say(_scroller, spoken);
        }
        Load(entry, version, dates);
    }

    /// <summary>The picture goes, and whatever was on its way.</summary>
    public void Close()
    {
        Entry = null;
        _loading.Cancel();
        Clear();
    }

    /// <summary>Everything looks different from now on.</summary>
    public void Renew(HistoryDates dates)
    {
        if (Entry is { } entry) Load(entry, _version, dates);
    }

    public void TakeKeyboard() => _scroller.Focus(FocusState.Programmatic);

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;

    private string Measures(int width, int height, HistoryDates dates) =>
        FormattableString.Invariant($"{width} × {height} · {dates.Moment(Entry!.Date)}");

    private Button Arrow(string glyph, HorizontalAlignment side, int distance)
    {
        var button = TextButton("", () => Stepped?.Invoke(distance));
        button.Content = Sign(glyph, "ToolSignStyle");
        (button.Width, button.Height, button.Padding) = (40, 40, new Thickness(0));
        (button.CornerRadius, button.Margin) = (new CornerRadius(20), new Thickness(12));
        (button.HorizontalAlignment, button.VerticalAlignment) = (side, VerticalAlignment.Center);
        // The arrow keys do the same.
        button.IsTabStop = false;
        return button;
    }

    // The picture

    private async void Load(CaptureEntry entry, int version, HistoryDates dates)
    {
        _loading.Cancel();
        var token = (_loading = new CancellationTokenSource()).Token;
        using var busy = PictureLoader.Expect();
        try
        {
            _file = null;
            _failure.Hide();
            var files = await Task.Run(() => _desk.Captures.Files(entry.Id), CancellationToken.None);
            if (token.IsCancellationRequested) return;
            if (files is null)
            {
                Fail();
                return;
            }
            _about.Text = Measures(files.Width, files.Height, dates);
            _plan = PlanOf(entry, files);
            _outline.Visibility = Shown(entry.Style != OutputStyle.Transparent);
            Arrange();
            // Of a long image there is only the beginning in small.
            if (_loaded is null && files.Preview is { } preview && entry.Kind != CaptureKind.Long)
            {
                await Present(preview, (_, _) => 1, token);
                await Task.Delay(s_pause, token);
            }
            if (token.IsCancellationRequested) return;
            WaitVisibly(token);
            _file = await _finished.Get(entry.Id, version, token);
            if (token.IsCancellationRequested) return;
            if (_file is null) Fail();
            else await Sharpen(isNew: true, token);
        }
        catch (OperationCanceledException)
        {
            // Somebody looks at another one by now.
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            if (!token.IsCancellationRequested) Fail();
        }
        finally
        {
            if (!token.IsCancellationRequested) _ring.Visibility = Visibility.Collapsed;
        }
    }

    private PicturePlan PlanOf(CaptureEntry entry, CaptureFiles files)
    {
        var look = OutputLook.Of(StyleSettings.Of(_desk.Preferences), entry.Style);
        return PicturePlan.Of(entry, files.Width, files.Height, look, _desk.Preferences.Get(Key.Scale) == ImageScale.Single);
    }

    /// <summary>Reads the finished image again when it has too few pixels for how large it is shown.</summary>
    /// <param name="isNew">What is there is another image, or only a small one.</param>
    private async Task Sharpen(bool isNew, CancellationToken token)
    {
        if (_plan is not { } plan || _file is not { } file) return;
        var density = Density * _fitting * _scroller.ZoomFactor;
        if (!isNew && _loaded is { } loaded && !plan.NeedsMore(loaded.Width, density)) return;
        var (wanted, _) = plan.PixelsFor(density);
        await Present(file, (width, _) => (double)wanted / width, token);
        if (_loaded is null && !token.IsCancellationRequested) Fail();
    }

    private async Task Present(string file, Func<int, int, double> share, CancellationToken token)
    {
        var pixels = await PictureLoader.LoadCapture(file, share, token);
        if (pixels is null) return;
        var picture = await LoadedPicture.Of(pixels);
        if (token.IsCancellationRequested)
        {
            picture.Dispose();
            return;
        }
        var before = _loaded;
        _loaded = picture;
        _picture.Source = picture.Source;
        before?.Dispose();
        _ring.Visibility = Visibility.Collapsed;
        Arrange();
    }

    /// <summary>Most pictures are there before anybody could see that there is something to wait for.</summary>
    private async void WaitVisibly(CancellationToken token)
    {
        await Task.Delay(s_patience, CancellationToken.None);
        if (!token.IsCancellationRequested && _loaded is null && _file is null) _ring.Visibility = Visibility.Visible;
    }

    private void Fail()
    {
        _ring.Visibility = Visibility.Collapsed;
        // A small picture is better than none.
        if (_loaded is null) _failure.Show("\uE7BA", "editor.failed", "history.preview.failed.note");
    }

    private void Clear()
    {
        _picture.Source = null;
        _loaded?.Dispose();
        (_loaded, _plan, _file) = (null, null, null);
        _ring.Visibility = _outline.Visibility = Visibility.Collapsed;
        _failure.Hide();
        _scroller.ChangeView(0, 0, 1, disableAnimation: true);
    }

    // Its place

    /// <summary>In the middle as long as all of it can be seen.</summary>
    private void Arrange()
    {
        var (width, height) = (_stage.ActualWidth, _stage.ActualHeight);
        if (_plan is not { } plan || width <= 2 * Inset || height <= 2 * Inset) return;
        _fitting = plan.Fitting((width - 2 * Inset, height - 2 * Inset));
        _scroller.MaxZoomFactor = (float)PicturePlan.MostZoom(_fitting);
        var wide = plan.Width * _fitting;
        // The look may be another one than at that time, and the small picture must not be stretched because of it.
        var high = _loaded is { } loaded ? wide * loaded.Height / loaded.Width : plan.Height * _fitting;
        (_frame.Width, _frame.Height) = (wide, high);
        (_page.Width, _page.Height) = (Math.Max(width, wide + 2 * Inset), Math.Max(height, high + 2 * Inset));
        ShowZoom();
    }

    private void ShowZoom()
    {
        var most = PicturePlan.MostZoom(_fitting);
        _zoom.Visibility = Shown(_plan is not null);
        _zoom.Show(_fitting * _scroller.ZoomFactor, _scroller.ZoomFactor > 1.001, _scroller.ZoomFactor < most - 0.001);
    }

    /// <param name="zoom">Compared with the size at which all of it can be seen.</param>
    public void ZoomTo(double zoom)
    {
        var (before, after) = ((double)_scroller.ZoomFactor, Math.Clamp(zoom, 1, PicturePlan.MostZoom(_fitting)));
        // What is in the middle stays there.
        double Kept(double offset, double view) => Math.Max((offset + view / 2) / before * after - view / 2, 0);
        _scroller.ChangeView(
            Kept(_scroller.HorizontalOffset, _scroller.ViewportWidth), Kept(_scroller.VerticalOffset, _scroller.ViewportHeight), (float)after,
            Motion.IsCalm);
    }
}
