using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;

namespace Screenshot.Studio.Desktop;

/// <summary>
/// A picture that XAML can show. The garbage collector does not know how large it is, so whoever has it has to dispose of it, and not before
/// nothing shows it any more.
/// </summary>
internal sealed partial class LoadedPicture : IDisposable
{
    private readonly SoftwareBitmap _pixels;
    private readonly SoftwareBitmapSource _source;

    private LoadedPicture(SoftwareBitmap pixels, SoftwareBitmapSource source) =>
        (_pixels, _source, Width, Height) = (pixels, source, pixels.PixelWidth, pixels.PixelHeight);

    /// <summary>In pixels, like the height.</summary>
    public int Width { get; }

    public int Height { get; }

    public ImageSource Source => _source;

    /// <param name="pixels">Belong to the picture from now on.</param>
    public static async Task<LoadedPicture> Of(SoftwareBitmap pixels)
    {
        var source = new SoftwareBitmapSource();
        await source.SetBitmapAsync(pixels);
        return new LoadedPicture(pixels, source);
    }

    public void Dispose()
    {
        _source.Dispose();
        _pixels.Dispose();
    }
}
