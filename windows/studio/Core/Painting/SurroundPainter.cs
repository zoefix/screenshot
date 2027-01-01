using System.Runtime.InteropServices;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Movies;

namespace Screenshot.Studio.Painting;

/// <summary>
/// Draws what is around a movie, with the same code as for every finished image, and leaves a hole where the movie is to be seen. So its
/// corners are as round as in the file that somebody gets.
/// </summary>
public sealed unsafe class SurroundPainter
{
    private byte[] _content = [];
    private byte[] _cover = [];

    /// <summary>How large the sheet has to be for a movie and everything around it, in pixels.</summary>
    /// <param name="width">Of the movie in points, like the height.</param>
    /// <param name="density">Pixels for each point of the sheet.</param>
    public static (int Width, int Height) SizeFor(double width, double height, Pose pose, double density)
    {
        var room = pose.Room;
        return (Pixels(width + room.Left + room.Right) + 2, Pixels(height + room.Top + room.Bottom) + 2);

        int Pixels(double points) => Math.Max((int)Math.Ceiling(points * pose.Zoom * density), 1);
    }

    /// <summary>Draws into the middle of the sheet, and leaves the rest of it transparent.</summary>
    /// <param name="width">Of the movie in points, like the height.</param>
    /// <returns>Where everything is on the sheet, and where the movie goes.</returns>
    public (Placement Whole, PixelArea Movie) Paint(double width, double height, Pose pose, Ground ground, Paper paper, Sheet sheet)
    {
        sheet.Bytes.Clear();
        var stops = stackalloc ScColorStop[3];
        fixed (byte* photo = (ground as Ground.Picture)?.Photo.Pixels)
        {
            var look = PreviewPainter.Describe(pose, ground, stops, photo);
            var scale = pose.Zoom * sheet.Density;
            int wide, high;
            nuint wholeWidth, wholeHeight;
            do
            {
                look.Scale = scale;
                (wide, high) = (Math.Max((int)Math.Round(width * scale), 1), Math.Max((int)Math.Round(height * scale), 1));
                Native.Check(Native.sc_look_size((nuint)wide, (nuint)high, &look, &wholeWidth, &wholeHeight), nameof(Native.sc_look_size));
                // Every length is rounded by itself, which can add up to a few pixels too much.
                scale *= 0.995;
            }
            while (wholeWidth > (nuint)sheet.Width || wholeHeight > (nuint)sheet.Height);

            var (left, top) = ((sheet.Width - (int)wholeWidth) / 2, (sheet.Height - (int)wholeHeight) / 2);
            var (innerLeft, innerTop) = ((int)Math.Round(pose.Room.Left * look.Scale), (int)Math.Round(pose.Room.Top * look.Scale));
            var movie = new PixelArea(
                left + innerLeft, top + innerTop, Math.Min(wide, (int)wholeWidth - innerLeft), Math.Min(high, (int)wholeHeight - innerTop));
            var whole = new Placement(left, top, (int)wholeWidth, (int)wholeHeight, movie.Top + movie.Height, look.Scale);

            // Black adds nothing where a corner lets something of the background through.
            Prepare(wide, high, shade: 0);
            fixed (byte* content = _content)
            {
                var stride = (nuint)sheet.Width * 4;
                var output = new ScImage
                {
                    Data = sheet.Pixels + (nuint)top * stride + (nuint)left * 4, Width = wholeWidth, Height = wholeHeight, Stride = stride,
                };
                var black = Image(content, wide, high);
                Native.Check(Native.sc_look_render(&black, &look, &output), nameof(Native.sc_look_render));
            }
            if (ground is Ground.Checkerboard) PreviewPainter.LayUnder(sheet, whole, paper);
            PreviewPainter.Outline(sheet, whole, paper);
            Open(sheet, movie, wide, high, look);
            return (whole, movie);
        }
    }

    /// <summary>Lets everybody see through where the movie is, except for what its corners leave free.</summary>
    private void Open(Sheet sheet, PixelArea movie, int wide, int high, ScLook look)
    {
        var size = checked(wide * high * 4);
        if (_cover.Length < size) _cover = new byte[size];
        Prepare(wide, high, shade: 255);
        fixed (byte* content = _content, cover = _cover)
        {
            var corners = new ScLook { Scale = look.Scale, CornerRadius = look.CornerRadius };
            var (white, output) = (Image(content, wide, high), Image(cover, wide, high));
            Native.Check(Native.sc_look_render(&white, &corners, &output), nameof(Native.sc_look_render));
        }
        for (var row = 0; row < movie.Height; row++)
        {
            var line = sheet.Bytes.Slice(((movie.Top + row) * sheet.Width + movie.Left) * 4, movie.Width * 4);
            var covered = _cover.AsSpan(row * wide * 4, movie.Width * 4);
            var pixels = MemoryMarshal.Cast<byte, uint>(line);
            for (var column = 0; column < pixels.Length; column++)
            {
                var free = (byte)(255 - covered[column * 4 + 3]);
                // Nearly all of them.
                if (free == 0) pixels[column] = 0;
                else Thin(line.Slice(column * 4, 4), free);
            }
        }
    }

    /// <summary>No color may be stronger than the pixel is opaque.</summary>
    private static void Thin(Span<byte> pixel, byte opacity)
    {
        for (var channel = 0; channel < 3; channel++) pixel[channel] = Math.Min(pixel[channel], opacity);
        pixel[3] = opacity;
    }

    /// <summary>An opaque picture of a single shade in the place of the movie.</summary>
    private void Prepare(int wide, int high, byte shade)
    {
        var size = checked(wide * high * 4);
        if (_content.Length < size) _content = new byte[size];
        var pixels = _content.AsSpan(0, size);
        pixels.Fill(shade);
        for (var at = 3; at < pixels.Length; at += 4) pixels[at] = 255;
    }

    private static ScImage Image(byte* pixels, int width, int height) =>
        new() { Data = pixels, Width = (nuint)width, Height = (nuint)height, Stride = (nuint)width * 4 };
}
