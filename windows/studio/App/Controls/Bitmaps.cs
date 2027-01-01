using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml.Media.Imaging;
using Screenshot.Studio.Painting;

namespace Screenshot.Studio.Controls;

/// <summary>Pictures whose pixels this program knows or draws itself: 8 bit BGRA, premultiplied, without gaps.</summary>
internal static class Bitmaps
{
    public static WriteableBitmap Of(byte[] pixels, int width, int height)
    {
        var bitmap = new WriteableBitmap(width, height);
        pixels.CopyTo(bitmap.PixelBuffer);
        bitmap.Invalidate();
        return bitmap;
    }

    /// <summary>Lets somebody draw into a picture, and shows what has come of it.</summary>
    /// <param name="density">Pixels for each point of it.</param>
    public static unsafe void Draw(WriteableBitmap bitmap, double density, Action<Sheet> draw)
    {
        var buffer = bitmap.PixelBuffer;
        if (!WindowsRuntimeMarshal.TryGetDataUnsafe(buffer, out var pixels))
        {
            throw new InvalidOperationException("The pixels of a picture are out of reach.");
        }
        draw(new Sheet((byte*)pixels, bitmap.PixelWidth, bitmap.PixelHeight, density));
        GC.KeepAlive(buffer);
        bitmap.Invalidate();
    }
}
