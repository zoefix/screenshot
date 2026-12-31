using System.Runtime.InteropServices;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Painting;

namespace Screenshot.Studio.Pictures;

/// <summary>What the screen shows where a window is, with everything that lies on it. 8 bit BGRA without gaps between the rows.</summary>
internal sealed unsafe class Capture
{
    /// <summary>Of the corners of a window on Windows 11, in points. A little more than it is, because their edge is soft.</summary>
    private const double CornerRadius = 8.5;

    private const uint VisibleFrame = 9;
    private const uint CopyWithLayers = 0x00CC0020 | 0x40000000;

    private readonly byte[] _pixels;
    private readonly int _width;
    private readonly int _height;
    private readonly double _scale;

    private Capture(byte[] pixels, int width, int height, double scale) =>
        (_pixels, _width, _height, _scale) = (pixels, width, height, scale);

    public static Capture Of(nint window)
    {
        Win32.Edges edges;
        if (Win32.DwmGetWindowAttribute(window, VisibleFrame, &edges, (uint)sizeof(Win32.Edges)) != 0)
        {
            throw new InvalidOperationException("Nobody knows where the window is.");
        }
        var (width, height) = (edges.Right - edges.Left, edges.Bottom - edges.Top);
        var screen = Win32.GetDC(0);
        var memory = Win32.CreateCompatibleDC(screen);
        // A negative height puts the top row first.
        var header = new Win32.BitmapHeader
        {
            Size = (uint)sizeof(Win32.BitmapHeader), Width = width, Height = -height, Planes = 1, BitCount = 32,
        };
        byte* data;
        var bitmap = Win32.CreateDIBSection(memory, &header, 0, &data, 0, 0);
        try
        {
            if (bitmap == 0) throw new InvalidOperationException($"There is no memory for {width} × {height} pixels.");
            var before = Win32.SelectObject(memory, bitmap);
            var isCopied = Win32.BitBlt(memory, 0, 0, width, height, screen, edges.Left, edges.Top, CopyWithLayers);
            var error = Marshal.GetLastPInvokeError();
            Win32.SelectObject(memory, before);
            if (!isCopied) throw new InvalidOperationException($"The screen cannot be copied, error {error}.");
            var pixels = new ReadOnlySpan<byte>(data, checked(width * height * 4)).ToArray();
            for (var at = 3; at < pixels.Length; at += 4) pixels[at] = 255;
            return new Capture(pixels, width, height, Win32.GetDpiForWindow(window) / 96.0);
        }
        finally
        {
            Win32.DeleteObject(bitmap);
            Win32.DeleteDC(memory);
            Win32.ReleaseDC(0, screen);
        }
    }

    public bool IsSame(Capture other) => _pixels.AsSpan().SequenceEqual(other._pixels);

    /// <summary>Without what shows of the desktop in the corners.</summary>
    public byte[] ToPng()
    {
        if (Environment.OSVersion.Version.Build >= 22_000) CutCorners();
        return Png.Encode(_pixels, _width, _height);
    }

    private void CutCorners()
    {
        var radius = CornerRadius * _scale;
        var size = Math.Min((int)Math.Ceiling(radius), Math.Min(_width, _height) / 2);
        for (var row = 0; row < size; row++)
        {
            for (var column = 0; column < size; column++)
            {
                var (across, down) = (radius - column - 0.5, radius - row - 0.5);
                var share = Math.Clamp(radius - Math.Sqrt(across * across + down * down) + 0.5, 0, 1);
                if (share >= 1) continue;
                Fade(column, row, share);
                Fade(_width - 1 - column, row, share);
                Fade(column, _height - 1 - row, share);
                Fade(_width - 1 - column, _height - 1 - row, share);
            }
        }
    }

    /// <summary>All four channels, because the pixels are premultiplied.</summary>
    private void Fade(int column, int row, double share)
    {
        var pixel = _pixels.AsSpan((row * _width + column) * 4, 4);
        for (var channel = 0; channel < 4; channel++) pixel[channel] = (byte)Math.Round(pixel[channel] * share);
    }
}
