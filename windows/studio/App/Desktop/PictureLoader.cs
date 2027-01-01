using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Painting;
using Windows.Graphics.Imaging;

namespace Screenshot.Studio.Desktop;

/// <summary>Reads pictures, with no more pixels than somebody is going to see.</summary>
internal static class PictureLoader
{
    /// <summary>In pixels. Larger ones would take more memory than a preview is worth.</summary>
    private const uint LongestSide = 20_000;

    /// <summary>Of what this app has written itself, where long images can be longer.</summary>
    private const uint LongestCapture = 40_000;

    private static int s_pending;

    /// <summary>Somebody still waits for a picture.</summary>
    public static bool IsBusy => s_pending > 0;

    /// <summary>Somebody waits for a picture that nobody has begun to read yet. Ends when the result is disposed of.</summary>
    public static IDisposable Expect() => new Expectation();

    /// <summary>The file with the picture of a backdrop. Null when it is gone, or when the backdrop is made of colors.</summary>
    public static string? FileOf(Backdrop? backdrop, ToStudio.About about)
    {
        var file = backdrop switch
        {
            Backdrop.Wallpaper => about.Wallpaper,
            Backdrop.Picture picture => Own(picture.Name, about.Backdrops),
            _ => null,
        };
        return File.Exists(file) ? file : null;
    }

    /// <summary>The picture, just large enough to cover this many pixels, or null when nobody can read it.</summary>
    public static async Task<Photo?> Load(string file, int width, int height)
    {
        s_pending++;
        try
        {
            using var stream = File.OpenRead(file).AsRandomAccessStream();
            var decoder = await BitmapDecoder.CreateAsync(stream);
            var (wide, high) = (decoder.OrientedPixelWidth, decoder.OrientedPixelHeight);
            if (wide == 0 || high == 0 || Math.Max(wide, high) > LongestSide) return null;
            var share = Math.Min(Math.Max((double)width / wide, (double)height / high), 1);
            var scaledWidth = Math.Max((uint)Math.Ceiling(wide * share), 1);
            var scaledHeight = Math.Max((uint)Math.Ceiling(high * share), 1);
            // The transform counts before the picture is turned the right way up.
            var isTurned = wide != decoder.PixelWidth;
            var transform = new BitmapTransform
            {
                ScaledWidth = isTurned ? scaledHeight : scaledWidth, ScaledHeight = isTurned ? scaledWidth : scaledHeight,
                InterpolationMode = BitmapInterpolationMode.Fant,
            };
            var pixels = await decoder.GetPixelDataAsync(
                BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, transform, ExifOrientationMode.RespectExifOrientation,
                ColorManagementMode.ColorManageToSRgb);
            var bytes = pixels.DetachPixelData();
            if (bytes.Length != checked((int)(scaledWidth * scaledHeight * 4))) return null;
            for (var at = 3; at < bytes.Length; at += 4) bytes[at] = 255;
            return new Photo(bytes, (int)scaledWidth, (int)scaledHeight);
        }
        // Whatever is wrong with a picture, there is a color that takes its place.
        catch (Exception error)
        {
            Trouble.Note(error);
            return null;
        }
        finally
        {
            s_pending--;
        }
    }

    /// <summary>
    /// A picture that this app has written, or null when nobody can read it or wants it any more. Whoever gets it disposes of it.
    /// </summary>
    /// <param name="share">Gets its width and height in pixels, and tells how much of them is enough, from 0 to 1.</param>
    /// <param name="tallest">Of a picture that is taller than that, compared with its width, there is only the beginning.</param>
    public static async Task<SoftwareBitmap?> LoadCapture(
        string file, Func<int, int, double> share, CancellationToken token, double tallest = double.PositiveInfinity)
    {
        s_pending++;
        try
        {
            // Whoever deletes the capture in the meantime must not have to wait for this.
            const FileShare everything = FileShare.ReadWrite | FileShare.Delete;
            using var source = new FileStream(file, FileMode.Open, FileAccess.Read, everything);
            using var stream = source.AsRandomAccessStream();
            var decoder = await BitmapDecoder.CreateAsync(stream);
            var (wide, high) = (decoder.PixelWidth, decoder.PixelHeight);
            if (wide == 0 || high == 0 || Math.Max(wide, high) > LongestCapture || token.IsCancellationRequested) return null;
            var transform = new BitmapTransform { InterpolationMode = BitmapInterpolationMode.Fant };
            var part = Math.Min(wide * tallest, high);
            var wanted = share((int)wide, (int)Math.Ceiling(part));
            // A few pixels less would only make it soft.
            if (wanted >= 0.98) wanted = 1;
            var (scaledWidth, scaledHeight) = (Scaled(wide, wanted), Scaled(high, wanted));
            if (wanted < 1) (transform.ScaledWidth, transform.ScaledHeight) = (scaledWidth, scaledHeight);
            // This is counted in the pixels that are left.
            if (part < high)
            {
                transform.Bounds = new BitmapBounds { Width = scaledWidth, Height = Math.Min(Scaled(part, wanted), scaledHeight) };
            }
            return await decoder.GetSoftwareBitmapAsync(
                BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, transform, ExifOrientationMode.IgnoreExifOrientation,
                ColorManagementMode.DoNotColorManage);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            return null;
        }
        finally
        {
            s_pending--;
        }
    }

    private static uint Scaled(double pixels, double share) => Math.Max((uint)Math.Round(pixels * share), 1);

    /// <summary>The other program has written it. The name becomes part of a path, so nothing but an identifier may pass.</summary>
    private static string? Own(string name, string folder) =>
        Guid.TryParseExact(name, "D", out _) ? Path.Combine(folder, $"{name}.jpg") : null;

    private sealed class Expectation : IDisposable
    {
        public Expectation() => s_pending++;

        public void Dispose() => s_pending--;
    }
}
