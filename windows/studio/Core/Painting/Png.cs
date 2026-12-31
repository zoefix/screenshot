namespace Screenshot.Studio.Painting;

public static unsafe class Png
{
    /// <summary>A PNG of pixels without gaps between their rows, 8 bit BGRA, premultiplied.</summary>
    public static byte[] Encode(ReadOnlySpan<byte> pixels, int width, int height)
    {
        ArgumentOutOfRangeException.ThrowIfNotEqual(pixels.Length, checked(width * height * 4));
        fixed (byte* data = pixels)
        {
            var image = new ScImage { Data = data, Width = (nuint)width, Height = (nuint)height, Stride = (nuint)width * 4 };
            var options = new ScPngOptions { Effort = 1 };
            ScBuffer png;
            Native.Check(Native.sc_png_encode(&image, null, &options, &png), nameof(Native.sc_png_encode));
            try
            {
                return new ReadOnlySpan<byte>(png.Data, checked((int)png.Length)).ToArray();
            }
            finally
            {
                Native.sc_buffer_free(png);
            }
        }
    }
}
