using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.History;

/// <summary>Reads the small pictures of captures, for as long as somebody can see them.</summary>
internal sealed class CaptureThumbnails(ICaptureStore store)
{
    /// <summary>Height to width. A long image as a whole would only be a line.</summary>
    public const double Tallest = 1.5;

    /// <summary>More at the same time would mostly wait for each other.</summary>
    private readonly SemaphoreSlim _turns = new(4);

    /// <summary>Gives a cell the picture of its capture, unless it has that already or is about to get it.</summary>
    /// <param name="density">Pixels that the screen has for each point.</param>
    public async void Load(CaptureCell cell, PictureKey key, double density)
    {
        if (cell.Entry is not { } entry || cell.Wanted == key) return;
        cell.Loading?.Cancel();
        var loading = cell.Loading = new CancellationTokenSource();
        cell.Wanted = key;
        using var busy = PictureLoader.Expect();
        try
        {
            // Whoever scrolls fast has passed most captures before it is their turn.
            await _turns.WaitAsync(loading.Token);
        }
        catch (OperationCanceledException)
        {
            return;
        }
        LoadedPicture? picture = null;
        var isWhole = true;
        try
        {
            var file = await Task.Run(() => FileOf(entry));
            var tallest = entry.Kind == CaptureKind.Long ? Tallest : double.PositiveInfinity;
            var pixels = file is null ? null : await PictureLoader.LoadCapture(file, Share, loading.Token, tallest);
            if (pixels is not null) picture = await LoadedPicture.Of(pixels);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        finally
        {
            _turns.Release();
        }
        if (loading.IsCancellationRequested || cell.Wanted != key) picture?.Dispose();
        else if (picture is null) cell.ShowNothing();
        else cell.Fill(picture, isWhole, density);

        double Share(int width, int height)
        {
            var share = Math.Min((double)key.Width / width, (double)key.Height / height);
            isWhole = share >= 1;
            return share;
        }
    }

    /// <summary>The image itself has to do when there is no preview, but not one that takes up hundreds of megabytes.</summary>
    private string? FileOf(CaptureEntry entry)
    {
        var files = store.Files(entry.Id);
        return files?.Preview ?? (entry.Kind == CaptureKind.Long ? null : files?.Image);
    }
}
