using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Painting;

/// <summary>Draws the sample in a certain look, with the same code as every finished image.</summary>
public sealed unsafe class PreviewPainter
{
    /// <summary>Of a square of the checkerboard, in points of the preview.</summary>
    private const double Square = 8;

    private byte[] _sample = [];
    private (int Width, int Height, Rgb Accent) _drawn;
    private byte[] _other = [];

    /// <summary>Draws into the middle of the sheet, and leaves the rest of it transparent.</summary>
    public Placement Paint(Scene scene, Sheet sheet)
    {
        sheet.Bytes.Clear();
        var placement = Paint(scene, scene.To, sheet);
        if (scene.Share < 1 && scene.From != scene.To)
        {
            var size = sheet.Bytes.Length;
            if (_other.Length == size) _other.AsSpan().Clear();
            else _other = new byte[size];
            fixed (byte* other = _other) Paint(scene, scene.From, new Sheet(other, sheet.Width, sheet.Height, sheet.Density));
            Mix(sheet.Bytes, _other, scene.Share);
        }
        return placement;
    }

    /// <summary>What there is on average in a part of a sheet. The channels go from 0 to 1.</summary>
    public static (double Red, double Green, double Blue) Average(Sheet sheet, int left, int top, int right, int bottom)
    {
        long red = 0, green = 0, blue = 0, count = 0;
        for (var row = top; row < bottom; row++)
        {
            var line = sheet.Bytes.Slice((row * sheet.Width + left) * 4, Math.Max(right - left, 0) * 4);
            for (var at = 0; at < line.Length; at += 4)
            {
                blue += line[at];
                green += line[at + 1];
                red += line[at + 2];
                count++;
            }
        }
        var most = 255.0 * Math.Max(count, 1);
        return (red / most, green / most, blue / most);
    }

    private Placement Paint(Scene scene, Ground ground, Sheet sheet)
    {
        var stops = stackalloc ScColorStop[3];
        fixed (byte* photo = (ground as Ground.Picture)?.Photo.Pixels)
        {
            var look = Describe(scene.Pose, ground, stops, photo);
            var scale = scene.Pose.Zoom * sheet.Density;
            int width, height;
            nuint wholeWidth, wholeHeight;
            do
            {
                look.Scale = scale;
                width = Math.Max((int)Math.Round(SamplePicture.Width * scale), 1);
                height = Math.Max((int)Math.Round(SamplePicture.Height * scale), 1);
                var status = Native.sc_look_size((nuint)width, (nuint)height, &look, &wholeWidth, &wholeHeight);
                Native.Check(status, nameof(Native.sc_look_size));
                // Every length is rounded by itself, which can add up to a few pixels too much.
                scale *= 0.995;
            }
            while (wholeWidth > (nuint)sheet.Width || wholeHeight > (nuint)sheet.Height);

            var (left, top) = ((sheet.Width - (int)wholeWidth) / 2, (sheet.Height - (int)wholeHeight) / 2);
            var edge = top + (int)Math.Round(scene.Pose.Room.Top * look.Scale) + height;
            var placement = new Placement(left, top, (int)wholeWidth, (int)wholeHeight, edge, look.Scale);
            fixed (byte* sample = Sample(width, height, scene.Accent))
            {
                var stride = (nuint)sheet.Width * 4;
                var content = new ScImage { Data = sample, Width = (nuint)width, Height = (nuint)height, Stride = (nuint)width * 4 };
                var output = new ScImage
                {
                    Data = sheet.Pixels + (nuint)top * stride + (nuint)left * 4, Width = wholeWidth, Height = wholeHeight, Stride = stride,
                };
                Native.Check(Native.sc_look_render(&content, &look, &output), nameof(Native.sc_look_render));
            }
            if (ground is Ground.Checkerboard) LayUnder(sheet, placement, scene.Paper);
            Outline(sheet, placement, scene.Paper);
            return placement;
        }
    }

    /// <summary>The sample at this size. It stays the same while only what is around it changes.</summary>
    private byte[] Sample(int width, int height, Rgb accent)
    {
        if (_drawn == (width, height, accent)) return _sample;
        var size = checked(width * height * 4);
        if (_sample.Length != size) _sample = new byte[size];
        SamplePicture.Draw(_sample, width, height, accent);
        _drawn = (width, height, accent);
        return _sample;
    }

    /// <param name="stops">Room for three, which has to stay as long as the result is used, like the photo.</param>
    internal static ScLook Describe(Pose pose, Ground ground, ScColorStop* stops, byte* photo)
    {
        var look = new ScLook
        {
            CornerRadius = pose.CornerRadius,
            ShadowSigma = pose.Sigma,
            ShadowOffsetY = pose.OffsetY,
            ShadowOpacity = pose.Opacity,
            PaddingTop = pose.Room.Top,
            PaddingLeft = pose.Room.Left,
            PaddingBottom = pose.Room.Bottom,
            PaddingRight = pose.Room.Right,
        };
        switch (ground)
        {
            case Ground.Gradient { Colors: var colors }:
                stops[0] = Stop(0, colors.First);
                stops[1] = Stop(Backdrop.Colors.MiddlePosition, colors.Middle);
                stops[2] = Stop(1, colors.Last);
                look.Stops = stops;
                look.StopCount = 3;
                look.GradientAngle = Backdrop.Colors.Angle;
                break;
            case Ground.Picture { Photo: var picture }:
                look.Backdrop = new ScImage
                {
                    Data = photo, Width = (nuint)picture.Width, Height = (nuint)picture.Height, Stride = (nuint)picture.Width * 4,
                };
                break;
        }
        return look;
    }

    private static ScColorStop Stop(double position, Rgb color) =>
        new() { Position = position, Red = color.Red, Green = color.Green, Blue = color.Blue, Alpha = 255 };

    /// <summary>Shows where the finished image is transparent, and how far it goes.</summary>
    internal static void LayUnder(Sheet sheet, Placement place, Paper paper)
    {
        var square = Math.Max((int)Math.Round(Square * sheet.Density), 1);
        for (var row = 0; row < place.Height; row++)
        {
            var line = Row(sheet, place, row);
            for (var column = 0; column < place.Width; column++)
            {
                var pixel = line.Slice(column * 4, 4);
                var missing = 255 - pixel[3];
                if (missing == 0) continue;
                var shade = (row / square + column / square) % 2 == 0 ? paper.Dark : paper.Light;
                var added = (shade * missing + 127) / 255;
                pixel[0] = (byte)Math.Min(pixel[0] + added, 255);
                pixel[1] = (byte)Math.Min(pixel[1] + added, 255);
                pixel[2] = (byte)Math.Min(pixel[2] + added, 255);
                pixel[3] = 255;
            }
        }
    }

    /// <summary>
    /// A line of one pixel along the inside of the finished image, which may be as light or as dark as what is around it.
    /// </summary>
    internal static void Outline(Sheet sheet, Placement place, Paper paper)
    {
        for (var row = 0; row < place.Height; row++)
        {
            var line = Row(sheet, place, row);
            var isEnd = row == 0 || row == place.Height - 1;
            for (var at = 0; at < line.Length; at += isEnd ? 4 : Math.Max(line.Length - 4, 4)) Tint(line.Slice(at, 4), paper);
        }
    }

    private static void Tint(Span<byte> pixel, Paper paper)
    {
        // Where it is transparent there is nothing to tint.
        var shade = paper.Outline * pixel[3] / 255.0;
        for (var channel = 0; channel < 3; channel++)
        {
            pixel[channel] = (byte)Math.Round(pixel[channel] + (shade - pixel[channel]) * paper.OutlineOpacity);
        }
    }

    private static Span<byte> Row(Sheet sheet, Placement place, int row) =>
        sheet.Bytes.Slice(((place.Top + row) * sheet.Width + place.Left) * 4, place.Width * 4);

    private static void Mix(Span<byte> pixels, ReadOnlySpan<byte> other, double share)
    {
        var weight = (int)Math.Round(share * 256);
        for (var at = 0; at < pixels.Length; at++) pixels[at] = (byte)((pixels[at] * weight + other[at] * (256 - weight)) >> 8);
    }
}
