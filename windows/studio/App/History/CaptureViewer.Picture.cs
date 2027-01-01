using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.History;

/// <summary>Where the picture of a large capture comes from, and how large it is.</summary>
internal sealed partial class CaptureViewer
{
    /// <summary>Around the picture, in points.</summary>
    private const double Inset = 24;

    /// <summary>Whoever goes through many captures does not want to wait for each of them.</summary>
    private static readonly TimeSpan s_pause = TimeSpan.FromMilliseconds(160);
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);

    private CancellationTokenSource _loading = new();
    private LoadedPicture? _loaded;
    private PicturePlan? _plan;

    /// <summary>The finished image, as soon as there is one.</summary>
    private string? _file;
    private double _fitting = 1;

    private double Density => XamlRoot?.RasterizationScale ?? 1;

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
            Locate(entry, files);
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
            if (_loaded is not null && !token.IsCancellationRequested) Rest();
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
        ArrangeText(wide, high);
        (_page.Width, _page.Height) = (Math.Max(width, wide + 2 * Inset), Math.Max(height, high + 2 * Inset));
        ShowZoom();
    }

    private void ShowZoom()
    {
        var most = PicturePlan.MostZoom(_fitting);
        _zoom.Visibility = Shown(_plan is not null);
        _zoom.Show(_fitting * _scroller.ZoomFactor, _scroller.ZoomFactor > 1.001, _scroller.ZoomFactor < most - 0.001);
    }
}
