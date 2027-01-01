using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Painting;

/// <summary>A made-up page without words, as something to look at and to practise on. Scales to any size.</summary>
internal static class SamplePicture
{
    /// <summary>In points.</summary>
    public const double Width = 480;
    public const double Height = 270;

    private static readonly Rgb s_ink = new(28, 31, 38);
    private static readonly Rgb s_paper = new(255, 255, 255);

    /// <summary>Fills the whole picture, which has 8 bit BGRA pixels without gaps, top row first.</summary>
    public static void Draw(Span<byte> pixels, int width, int height, Rgb accent)
    {
        pixels.Fill(255);
        var pen = new Pen(pixels, width, height);
        Article(pen, accent);
        Buttons(pen, accent);
        Chart(pen, accent);
    }

    private static void Article(Pen pen, Rgb accent)
    {
        pen.Bar(26, 28, 176, 15, s_ink);
        pen.Bar(26, 52, 226, 7, s_ink, 0.28);
        ReadOnlySpan<(double Title, double First, double Second)> steps = [(104, 188, 0), (78, 206, 128), (92, 164, 0)];
        var y = 80.0;
        foreach (var (title, first, second) in steps)
        {
            pen.Bar(26, y, 17, 17, accent, 0.16);
            pen.Bar(32, y + 6, 5, 5, accent);
            pen.Bar(54, y + 2, title, 8, s_ink, 0.85);
            pen.Bar(54, y + 17, first, 6, s_ink, 0.2);
            y += 44;
            if (second == 0) continue;
            pen.Bar(54, y - 16, second, 6, s_ink, 0.2);
            y += 11;
        }
    }

    private static void Buttons(Pen pen, Rgb accent)
    {
        pen.Bar(26, 222, 80, 25, accent, radius: 7);
        pen.Bar(46, 231, 40, 7, s_paper);
        pen.Bar(114, 222, 72, 25, accent, 0.13, 7);
        pen.Bar(132, 231, 36, 7, accent);
    }

    private static void Chart(Pen pen, Rgb accent)
    {
        pen.Bar(300, 28, 154, 219, s_ink, 0.035, 12);
        pen.Bar(316, 45, 58, 8, s_ink, 0.85);
        pen.Bar(316, 60, 40, 6, s_ink, 0.2);
        ReadOnlySpan<double> values = [0.92, 0.78, 0.84, 0.6, 0.52, 0.44, 0.36];
        for (var index = 0; index < values.Length; index++)
        {
            var height = 118 * values[index];
            var opacity = index == values.Length - 1 ? 1 : 0.24;
            pen.Bar(316 + index * 18.4, 206 - height, 12, height, accent, opacity, 3);
        }
        pen.Bar(316, 222, 62, 7, accent);
    }
}

/// <summary>Draws in the coordinates of the sample picture.</summary>
internal readonly ref struct Pen(Span<byte> pixels, int width, int height)
{
    private readonly Span<byte> _pixels = pixels;
    private readonly double _scale = width / SamplePicture.Width;

    /// <summary>A rectangle whose ends are round unless there is a radius.</summary>
    public void Bar(double x, double y, double wide, double high, Rgb ink, double opacity = 1, double? radius = null)
    {
        var (halfWidth, halfHeight) = (wide * _scale / 2, high * _scale / 2);
        var (centerX, centerY) = (x * _scale + halfWidth, y * _scale + halfHeight);
        var round = Math.Min((radius ?? high / 2) * _scale, Math.Min(halfWidth, halfHeight));
        var (left, right) = Reach(centerX, halfWidth, width);
        var (top, bottom) = Reach(centerY, halfHeight, height);
        for (var row = top; row < bottom; row++)
        {
            var line = _pixels.Slice((row * width + left) * 4, (right - left) * 4);
            var fromTop = Math.Abs(row + 0.5 - centerY) - (halfHeight - round);
            for (var column = left; column < right; column++)
            {
                var fromLeft = Math.Abs(column + 0.5 - centerX) - (halfWidth - round);
                var (outerX, outerY) = (Math.Max(fromLeft, 0), Math.Max(fromTop, 0));
                var distance = Math.Min(Math.Max(fromLeft, fromTop), 0) + Math.Sqrt(outerX * outerX + outerY * outerY) - round;
                var share = Math.Clamp(0.5 - distance, 0, 1) * opacity;
                if (share <= 0) continue;
                var pixel = line.Slice((column - left) * 4, 4);
                pixel[0] = Blend(pixel[0], ink.Blue, share);
                pixel[1] = Blend(pixel[1], ink.Green, share);
                pixel[2] = Blend(pixel[2], ink.Red, share);
            }
        }
    }

    /// <summary>The pixels that a shape touches, as far as they are in the picture.</summary>
    private static (int From, int To) Reach(double center, double half, int limit) =>
        (Math.Clamp((int)Math.Floor(center - half), 0, limit), Math.Clamp((int)Math.Ceiling(center + half), 0, limit));

    private static byte Blend(byte below, byte above, double share) => (byte)Math.Round(below + (above - below) * share);
}
