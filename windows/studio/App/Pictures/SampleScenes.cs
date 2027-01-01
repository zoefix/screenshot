using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Pictures;

/// <summary>What could be on a screen, without a single word, so that it looks the same in all languages. Everything is made up.</summary>
internal static class SampleScenes
{
    private static readonly Rgb s_white = new(255, 255, 255);
    private static readonly Rgb s_ink = new(32, 34, 42);
    private static readonly Rgb s_frame = new(238, 240, 244);

    /// <summary>A page in a browser.</summary>
    public static Action<Sketch, double, double> Page(uint accent) => (sketch, width, height) =>
    {
        var color = Rgb.Of(accent);
        Window(sketch, width, height, s_frame, s_ink);
        sketch.Bar(12, 8, 176, 32, s_white, 8);
        sketch.Disc(24, 17, 14, color);
        sketch.Bar(46, 21, 92, 6, s_ink, 3, 0.6);
        sketch.Bar(0, 40, width, height - 40, s_white);
        sketch.Bar(92, 50, width - 184, 28, s_frame, 14);
        sketch.Bar(112, 61, 150, 6, s_ink, 3, 0.35);
        var (left, wide) = (width * 0.08, width * 0.5);
        sketch.Bar(left, 116, wide * 0.82, 20, s_ink, 5);
        sketch.Lines(left, 154, wide, 3, s_ink);
        sketch.Bar(left, 212, 104, 32, color, 7);
        sketch.Bar(left + 22, 225, 60, 6, s_white, 3);
        sketch.Bar(left + 116, 212, 96, 32, color, 7, 0.13);
        sketch.Bar(left + 138, 225, 52, 6, color, 3);
        Chart(sketch, width * 0.64, 108, width * 0.28, Math.Min(height - 148, 250), color);
        sketch.Lines(left, 286, wide, Math.Max((int)((height - 300) / 15), 0), s_ink);
    };

    /// <summary>A table with numbers, and a chart of them.</summary>
    public static void Table(Sketch sketch, double width, double height)
    {
        var green = Rgb.Of(0x107C41);
        Window(sketch, width, height, green, s_white);
        sketch.Bar(0, 40, width, 54, s_frame);
        for (var at = 20.0; at < width - 60; at += 52) sketch.Bar(at, 56, 28, 22, green, 5, at > 200 && at < 300 ? 0.9 : 0.25);
        sketch.Bar(0, 94, width, height - 94, s_white);
        sketch.Bar(0, 94, width, 24, s_frame);
        for (var row = 118.0; row < height; row += 26) sketch.Bar(0, row, width, 1, s_ink, 0, 0.1);
        for (var column = 44.0; column < width; column += 92)
        {
            sketch.Bar(column, 94, 1, height - 94, s_ink, 0, 0.1);
            for (var row = 0; row < (int)((height - 130) / 26); row++)
            {
                var length = 24 + (row * 37 + (int)column * 13) % 40;
                sketch.Bar(column + 82 - length, 128 + row * 26, length, 6, s_ink, 3, row == 0 ? 0.8 : 0.35);
            }
        }
        sketch.Shade(width * 0.5, 160, width * 0.42, height * 0.56, 8, Shadow.Soft);
        sketch.Bar(width * 0.5, 160, width * 0.42, height * 0.56, s_white, 8);
        Chart(sketch, width * 0.5, 160, width * 0.42, height * 0.56, green);
    }

    /// <summary>A program, as whoever writes it sees it.</summary>
    public static void Code(Sketch sketch, double width, double height)
    {
        Rgb[] inks = [Rgb.Of(0xC586C0), Rgb.Of(0x9CDCFE), Rgb.Of(0xDCDCAA), Rgb.Of(0xCE9178), Rgb.Of(0x6A9955)];
        Window(sketch, width, height, Rgb.Of(0x2B2B30), s_white);
        sketch.Bar(0, 40, 196, height - 64, Rgb.Of(0x232327));
        sketch.Bar(196, 40, width - 196, height - 64, Rgb.Of(0x1E1E1E));
        sketch.Bar(0, height - 24, width, 24, Rgb.Of(0x0E639C));
        for (var file = 0; file * 24 < height - 120; file++)
        {
            sketch.Bar(24 + (file % 4 == 0 ? 0 : 16), 62 + file * 24, 70 + file * 29 % 50, 6, s_white, 3, file == 3 ? 0.9 : 0.35);
        }
        for (var line = 0; line * 20 < height - 110; line++)
        {
            sketch.Bar(214, 60 + line * 20, 12, 6, s_white, 3, 0.2);
            var x = 246.0 + line % 7 * 20;
            for (var word = 0; word < 1 + line * 5 % 4; word++)
            {
                var length = 30 + (line * 31 + word * 47) % 84;
                if (x + length > width - 30) break;
                sketch.Bar(x, 60 + line * 20, length, 6, inks[(line + word * 2) % inks.Length], 3, 0.9);
                x += length + 10;
            }
        }
    }

    /// <summary>Two people who talk about something.</summary>
    public static void Chat(Sketch sketch, double width, double height)
    {
        var violet = Rgb.Of(0x5B5FC7);
        Rgb[] people = [Rgb.Of(0xE8825A), Rgb.Of(0x4AA3A2), violet, Rgb.Of(0xD0628F), Rgb.Of(0x6C8EBF)];
        Window(sketch, width, height, s_frame, s_ink);
        sketch.Bar(0, 40, 230, height - 40, Rgb.Of(0xF7F7FA));
        sketch.Bar(230, 40, width - 230, height - 40, s_white);
        for (var person = 0; person * 58 < height - 110; person++)
        {
            var y = 58 + person * 58;
            if (person == 1) sketch.Bar(8, y - 8, 214, 50, violet, 8, 0.12);
            sketch.Disc(20, y, 34, people[person % people.Length]);
            sketch.Bar(66, y + 6, 60 + person * 23 % 50, 7, s_ink, 3.5, 0.8);
            sketch.Bar(66, y + 21, 90 + person * 17 % 44, 6, s_ink, 3, 0.3);
        }
        var top = 66.0;
        for (var message = 0; top < height - 130; message++)
        {
            var (isOwn, lines) = (message % 2 == 1, 1 + message * 2 % 3);
            var (wide, high) = (160 + message * 71 % 130, 26 + lines * 15);
            var x = isOwn ? width - 30 - wide : 290;
            if (!isOwn) sketch.Disc(250, top, 30, people[1]);
            sketch.Bar(x, top, wide, high, isOwn ? violet : s_frame, 10, isOwn ? 0.16 : 1);
            sketch.Lines(x + 16, top + 15, wide - 32, lines, s_ink, 0.55);
            top += high + 18;
        }
        sketch.Bar(250, height - 56, width - 280, 36, s_frame, 18);
        sketch.Bar(270, height - 41, 120, 6, s_ink, 3, 0.25);
    }

    /// <summary>Hills in the evening.</summary>
    public static void Hills(Sketch sketch, double width, double height)
    {
        sketch.Slope(0, 0, width, height * 0.75, Rgb.Of(0x3B3E7A), Rgb.Of(0xF6B38E));
        sketch.Disc(width * 0.62, height * 0.34, height * 0.16, Rgb.Of(0xFFE9C9));
        (uint Color, double Top, double Swing, double Turns)[] hills =
            [(0xA5708C, 0.56, 0.07, 2.1), (0x6E5285, 0.66, 0.06, 3.3), (0x433F6E, 0.76, 0.05, 2.6), (0x25264A, 0.88, 0.04, 3.9)];
        foreach (var (color, top, swing, turns) in hills)
        {
            sketch.Ground(0, width, height, Rgb.Of(color), at =>
                height * (top + swing * Math.Sin(at * turns * Math.PI + top * 20) + swing / 3 * Math.Sin(at * turns * 9)));
        }
    }

    /// <summary>A whole screen with two windows on it.</summary>
    public static void Screen(Sketch sketch, double width, double height)
    {
        sketch.Slope(0, 0, width, height, Rgb.Of(0x1F4E8C), Rgb.Of(0x8FB8E8));
        sketch.Ground(0, width, height, Rgb.Of(0x5E93D1), at => height * (0.62 + 0.16 * Math.Sin(at * 4.2)));
        sketch.Ground(0, width, height, Rgb.Of(0x3C74B8), at => height * (0.8 + 0.1 * Math.Sin(at * 5.4 + 2)));
        Lay(width * 0.07, height * 0.09, 760, 560, Code);
        Lay(width * 0.4, height * 0.22, 760, 540, Page(0x0F6CBD));
        sketch.Bar(0, height - 48, width, 48, s_frame, 0, 0.92);
        Rgb[] signs = [Rgb.Of(0x0F6CBD), Rgb.Of(0xF2B84B), Rgb.Of(0x107C41), Rgb.Of(0x5B5FC7), Rgb.Of(0xD0628F)];
        for (var sign = 0; sign < signs.Length; sign++)
        {
            sketch.Bar(width / 2 - 110 + sign * 44, height - 38, 28, 28, signs[sign], 7);
        }

        void Lay(double x, double y, double wide, double high, Action<Sketch, double, double> scene)
        {
            sketch.Shade(x, y, wide, high, 8, Shadow.Soft);
            sketch.Within(x, y, 1, () => scene(sketch, wide, high));
        }
    }

    /// <summary>An article that goes on for a long time.</summary>
    public static void Article(Sketch sketch, double width, double height)
    {
        uint[] colors = [0x4C7DF0, 0xE8825A, 0x4AA3A2, 0xB45FC9, 0xF2B84B];
        sketch.Bar(0, 0, width, height, s_white);
        var (left, wide, top) = (width * 0.1, width * 0.8, 40.0);
        for (var part = 0; top < height - 300; part++)
        {
            var color = Rgb.Of(colors[part % colors.Length]);
            sketch.Bar(left, top, wide * (0.5 + part % 3 * 0.12), part == 0 ? 26 : 16, s_ink, 6);
            top += part == 0 ? 50 : 36;
            sketch.Slope(left, top, wide, 190, color, Rgb.Between(color, s_white, 0.55), 10);
            sketch.Disc(left + wide * 0.16, top + 50, 90, s_white, 0.35);
            sketch.Bar(left + wide * 0.44, top + 70, wide * 0.4, 50, s_white, 25, 0.35);
            sketch.Lines(left, top + 212, wide, 9, s_ink);
            top += 372;
        }
    }

    /// <summary>A small part of something: a question with two answers.</summary>
    public static void Question(Sketch sketch, double width, double height)
    {
        sketch.Bar(0, 0, width, height, s_white);
        sketch.Bar(24, 26, width * 0.52, 12, s_ink, 6);
        sketch.Lines(24, 56, width - 48, 3, s_ink);
        sketch.Bar(0, height - 62, width, 62, s_frame);
        sketch.Bar(width - 232, height - 47, 100, 32, Rgb.Of(0x0F6CBD), 6);
        sketch.Bar(width - 206, height - 34, 48, 6, s_white, 3);
        sketch.Bar(width - 124, height - 47, 100, 32, s_white, 6);
        sketch.Bar(width - 98, height - 34, 48, 6, s_ink, 3, 0.7);
    }

    /// <summary>A red frame and an arrow to it, as somebody draws them to point at something.</summary>
    public static void Marks(Sketch sketch, double width, double height)
    {
        var red = Rgb.Of(0xF0443A);
        var (x, y, wide, high) = (width * 0.62, height * 0.18, width * 0.32, height * 0.42);
        sketch.Bar(x, y, wide, 5, red, 2.5);
        sketch.Bar(x, y + high - 5, wide, 5, red, 2.5);
        sketch.Bar(x, y, 5, high, red, 2.5);
        sketch.Bar(x + wide - 5, y, 5, high, red, 2.5);
        for (var step = 0; step <= 60; step++)
        {
            var share = step / 60.0;
            sketch.Disc(x - 20 - 130 * share, y + high * 0.6 + 70 * share * share, 7, red);
        }
        for (var step = 0; step <= 14; step++)
        {
            sketch.Disc(x - 20 - step * 1.6, y + high * 0.6 - step * 1.3, 7, red);
            sketch.Disc(x - 20 - step * 1.1, y + high * 0.6 + step * 1.8, 7, red);
        }
    }

    /// <summary>A title bar with the three buttons in its corner.</summary>
    private static void Window(Sketch sketch, double width, double height, Rgb frame, Rgb ink)
    {
        sketch.Bar(0, 0, width, height, frame, 8);
        sketch.Bar(width - 118, 19, 11, 2, ink, 1, 0.7);
        sketch.Bar(width - 73, 15, 10, 10, ink, 2, 0.7);
        sketch.Bar(width - 71.5, 16.5, 7, 7, frame, 1);
        for (var step = 0; step <= 9; step++)
        {
            sketch.Disc(width - 28 + step, 15 + step, 2, ink, 0.7);
            sketch.Disc(width - 19 - step, 15 + step, 2, ink, 0.7);
        }
    }

    private static void Chart(Sketch sketch, double x, double y, double wide, double high, Rgb accent)
    {
        double[] values = [0.92, 0.78, 0.84, 0.6, 0.52, 0.44, 0.36];
        sketch.Bar(x, y, wide, high, s_ink, 10, 0.035);
        sketch.Bar(x + 18, y + 20, wide * 0.4, 8, s_ink, 4, 0.8);
        sketch.Bar(x + 18, y + 36, wide * 0.26, 6, s_ink, 3, 0.25);
        var (step, most) = ((wide - 36) / values.Length, high - 84);
        for (var index = 0; index < values.Length; index++)
        {
            var tall = most * values[index];
            var opacity = index == values.Length - 1 ? 1 : 0.28;
            sketch.Bar(x + 18 + index * step, y + high - 18 - tall, step * 0.66, tall, accent, 3, opacity);
        }
    }
}
