using Screenshot.Studio.Looks;
using Screenshot.Studio.Painting;

namespace Screenshot.Studio.Pictures;

/// <summary>A picture made of simple shapes with soft edges. Begins transparent, and everything is given in points.</summary>
/// <param name="width">In pixels, like the height.</param>
/// <param name="scale">Pixels for each point.</param>
internal sealed class Sketch(int width, int height, double scale)
{
    /// <summary>How long lines of a text are, compared with the longest.</summary>
    private static readonly double[] s_lengths = [0.97, 0.9, 1, 0.84, 0.94, 0.58];

    /// <summary>8 bit BGRA, premultiplied, top row first.</summary>
    private readonly byte[] _pixels = new byte[checked(width * height * 4)];

    /// <summary>The pixel in which the coordinates begin, and how large they are.</summary>
    private (double Left, double Top, double Scale) _ground = (0, 0, scale);

    public int Width => width;

    public int Height => height;

    public byte[] Pixels => _pixels;

    public byte[] ToPng() => Png.Encode(_pixels, width, height);

    /// <summary>Draws something at another place, and larger or smaller.</summary>
    public void Within(double x, double y, double factor, Action draw)
    {
        var before = _ground;
        _ground = (before.Left + x * before.Scale, before.Top + y * before.Scale, before.Scale * factor);
        draw();
        _ground = before;
    }

    public void Bar(double x, double y, double wide, double high, Rgb ink, double radius = 0, double opacity = 1) =>
        Slope(x, y, wide, high, ink, ink, radius, opacity);

    public void Disc(double x, double y, double side, Rgb ink, double opacity = 1) => Bar(x, y, side, side, ink, side / 2, opacity);

    /// <summary>Lines of a text.</summary>
    public void Lines(double x, double y, double wide, int count, Rgb ink, double opacity = 0.3, double high = 6, double gap = 15)
    {
        for (var line = 0; line < count; line++)
        {
            Bar(x, y + line * gap, wide * s_lengths[line % s_lengths.Length], high, ink, high / 2, opacity);
        }
    }

    /// <summary>A rectangle whose color changes from the top to the bottom.</summary>
    public void Slope(double x, double y, double wide, double high, Rgb upper, Rgb lower, double radius = 0, double opacity = 1)
    {
        var shape = Place(x, y, wide, high, radius);
        Paint(shape, 1, (row, distance) =>
        {
            var at = Math.Clamp((row - (shape.CenterY - shape.HalfHeight)) / (2 * shape.HalfHeight), 0, 1);
            return (upper == lower ? upper : Rgb.Between(upper, lower, at), Math.Clamp(0.5 - distance, 0, 1) * opacity);
        });
    }

    /// <summary>What a window throws on whatever is behind it.</summary>
    public void Shade(double x, double y, double wide, double high, double radius, Shadow shadow)
    {
        var sigma = shadow.Sigma * _ground.Scale;
        Paint(Place(x, y + shadow.OffsetY, wide, high, radius), shadow.Reach * _ground.Scale, (_, distance) =>
        {
            var share = Math.Clamp(1 - (distance + sigma) / (3.8 * sigma), 0, 1);
            return (default, shadow.Opacity * share * share);
        });
    }

    /// <summary>Everything below a line, such as hills.</summary>
    /// <param name="line">Gets a position from the left, from 0 to 1, and gives the height in points from the top.</param>
    public void Ground(double x, double wide, double bottom, Rgb ink, Func<double, double> line)
    {
        var (left, right) = Reach(_ground.Left + (x + wide / 2) * _ground.Scale, wide / 2 * _ground.Scale, width);
        var end = Math.Min(_ground.Top + bottom * _ground.Scale, height);
        for (var column = left; column < right; column++)
        {
            var top = _ground.Top + line(((column + 0.5 - _ground.Left) / _ground.Scale - x) / wide) * _ground.Scale;
            for (var row = Math.Max((int)Math.Floor(top), 0); row < end; row++) Blend(row, column, ink, Math.Clamp(row + 1 - top, 0, 1));
        }
    }

    /// <summary>Cuts off the corners of the whole picture.</summary>
    /// <param name="radius">In points.</param>
    public void Round(double radius)
    {
        var shape = new Shape(width / 2.0, height / 2.0, width / 2.0, height / 2.0, radius * _ground.Scale);
        for (var row = 0; row < height; row++)
        {
            for (var column = 0; column < width; column++)
            {
                var share = Math.Clamp(0.5 - shape.Distance(column + 0.5, row + 0.5), 0, 1);
                if (share >= 1) continue;
                foreach (ref var channel in At(row, column)) channel = (byte)Math.Round(channel * share);
            }
        }
    }

    /// <summary>Lays another picture on top, pixel for pixel.</summary>
    public void Put(Sketch other, double x, double y)
    {
        var left = (int)Math.Round(_ground.Left + x * _ground.Scale);
        var top = (int)Math.Round(_ground.Top + y * _ground.Scale);
        for (var row = 0; row < Math.Min(other.Height, height - top); row++)
        {
            for (var column = 0; column < Math.Min(other.Width, width - left); column++)
            {
                var above = other.At(row, column);
                var below = At(row + top, column + left);
                var rest = 1 - above[3] / 255.0;
                for (var channel = 0; channel < 4; channel++)
                {
                    below[channel] = (byte)Math.Round(above[channel] + below[channel] * rest);
                }
            }
        }
    }

    private Shape Place(double x, double y, double wide, double high, double radius)
    {
        var (halfWidth, halfHeight) = (wide * _ground.Scale / 2, high * _ground.Scale / 2);
        return new Shape(
            _ground.Left + x * _ground.Scale + halfWidth, _ground.Top + y * _ground.Scale + halfHeight, halfWidth, halfHeight,
            Math.Min(radius * _ground.Scale, Math.Min(halfWidth, halfHeight)));
    }

    /// <param name="reach">How far around the shape there is something to paint, in pixels.</param>
    /// <param name="ink">Gets the row and the distance to the edge, which is negative inside. Gives a color and how much of it.</param>
    private void Paint(Shape shape, double reach, Func<double, double, (Rgb Ink, double Share)> ink)
    {
        var (left, right) = Reach(shape.CenterX, shape.HalfWidth + reach, width);
        var (top, bottom) = Reach(shape.CenterY, shape.HalfHeight + reach, height);
        for (var row = top; row < bottom; row++)
        {
            for (var column = left; column < right; column++)
            {
                var (color, share) = ink(row + 0.5, shape.Distance(column + 0.5, row + 0.5));
                if (share > 0) Blend(row, column, color, share);
            }
        }
    }

    /// <summary>All four channels, because the pixels are premultiplied.</summary>
    private void Blend(int row, int column, Rgb ink, double share)
    {
        var pixel = At(row, column);
        pixel[0] = Mix(pixel[0], ink.Blue);
        pixel[1] = Mix(pixel[1], ink.Green);
        pixel[2] = Mix(pixel[2], ink.Red);
        pixel[3] = Mix(pixel[3], 255);

        byte Mix(byte below, byte above) => (byte)Math.Round(below + (above - below) * share);
    }

    private Span<byte> At(int row, int column) => _pixels.AsSpan((row * width + column) * 4, 4);

    /// <summary>The pixels that something touches, as far as they are in the picture.</summary>
    private static (int From, int To) Reach(double center, double half, int limit) =>
        (Math.Clamp((int)Math.Floor(center - half), 0, limit), Math.Clamp((int)Math.Ceiling(center + half), 0, limit));

    /// <summary>A rectangle with round corners, in pixels.</summary>
    private readonly record struct Shape(double CenterX, double CenterY, double HalfWidth, double HalfHeight, double Radius)
    {
        public double Distance(double x, double y)
        {
            var (across, down) = (Math.Abs(x - CenterX) - (HalfWidth - Radius), Math.Abs(y - CenterY) - (HalfHeight - Radius));
            var (outerX, outerY) = (Math.Max(across, 0), Math.Max(down, 0));
            return Math.Min(Math.Max(across, down), 0) + Math.Sqrt(outerX * outerX + outerY * outerY) - Radius;
        }
    }
}
