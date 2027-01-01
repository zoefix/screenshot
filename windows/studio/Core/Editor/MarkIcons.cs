namespace Screenshot.Studio.Editor;

/// <summary>A part of a picture in a square of <see cref="MarkIcons.Side"/> points: shapes to fill, or letters in the middle.</summary>
/// <param name="Shapes">Closed lines. Where one runs the other way round within another one, there is a hole.</param>
public sealed record IconPart(IReadOnlyList<(double X, double Y)[]> Shapes, double Opacity = 1)
{
    public string? Letters { get; init; }

    /// <summary>Of the font, in points.</summary>
    public double LetterSize { get; init; }
}

/// <summary>
/// The pictures on the buttons for annotations, the same as in the selection (windows/screenshot/src/overlay/icons.rs). The fonts of the
/// system have none for most of them. Lines become shapes here, because only those take the color of the button that they are on.
/// </summary>
public static class MarkIcons
{
    /// <summary>In points.</summary>
    public const double Side = 16;

    /// <summary>Half as thick as the lines are.</summary>
    private const double Half = 0.7;

    /// <summary>More corners than anybody can see at this size.</summary>
    private const int Corners = 32;

    /// <summary>The filled half of something that is flipped.</summary>
    private static readonly (double X, double Y)[] s_corner = [(10, 3.1), (15.1, 12.3), (10, 12.3)];

    public static IReadOnlyList<IconPart> Tool(string tool) => tool switch
    {
        "arrow" => [Lines([(3.5, 12.5), (12.3, 3.7)], [(6.2, 3.5), (12.5, 3.5), (12.5, 9.8)])],
        "rectangle" => [Frame(1.9, 3.4, 12.2, 9.2, 2.2)],
        "ellipse" => [Ring(8, 8, 6.1)],
        "pen" => [Lines([(2.9, 13.1), (3.7, 9.9), (10.7, 2.9), (13.1, 5.3), (6.1, 12.3), (2.9, 13.1)], [(9.2, 4.4), (11.6, 6.8)])],
        "highlighter" =>
        [
            Lines([(5, 7.9), (10.1, 2.8), (12.9, 5.6), (7.8, 10.7), (5, 7.9)], [(5, 7.9), (4.3, 11.4), (7.8, 10.7)]),
            Lines([(2.8, 13.9), (13.2, 13.9)]),
        ],
        "text" => [Words("Aa", 12.5)],
        "counter" => [Ring(8, 8, 6.3), Words("1", 9.5)],
        "redaction" => Symbol("pixels"),
        "spotlight" => [Ring(8, 8, 2.9), Lines([.. Enumerable.Range(0, 8).Select(Ray)])],
        "magnifier" => [Ring(6.9, 6.9, 4.8), Lines([(10.2, 10.2), (13.5, 13.5)], [(5.1, 6.9), (8.7, 6.9)], [(6.9, 5.1), (6.9, 8.7)])],
        "stamp" =>
        [
            Ring(8, 8, 6.3), Dots((5.9, 6.5, 0.9), (10.1, 6.5, 0.9)), Lines(Curve((5.2, 9.3), (6.2, 11.7), (9.8, 11.7), (10.8, 9.3))),
        ],
        _ => [],
    };

    /// <param name="name">As the options of the engine call it (windows/marks/src/options.rs), or <c>flip</c> or <c>secrets</c>.</param>
    public static IReadOnlyList<IconPart> Symbol(string name) => name switch
    {
        "arrow" => Tool("arrow"),
        "bent" => [Lines(Curve((3.4, 12.8), (3.6, 7.4), (7.2, 5), (12.4, 5.3)), [(9.5, 2.4), (12.8, 5.3), (9.7, 8.4)])],
        "line" => [Lines([(3.3, 12.7), (12.7, 3.3)])],
        "hollow" => [Frame(2.6, 2.6, 10.8, 10.8, 2.4)],
        "tinted" => [Fill(2.6, 2.6, 10.8, 10.8, 2.4, 0.35), Frame(2.6, 2.6, 10.8, 10.8, 2.4)],
        "solid" => [Fill(2.6, 2.6, 10.8, 10.8, 2.4)],
        "letter" => [Words("A", 13)],
        "label" => [Fill(1.6, 2.4, 12.8, 11.2, 2.8, 0.3), Words("A", 10.5)],
        "leading" => [Paragraph(_ => 2.8)],
        "center" => [Paragraph(length => 8 - length / 2)],
        "trailing" => [Paragraph(length => 13.2 - length)],
        "pixels" => [.. Enumerable.Range(0, 9).Select(Pixel)],
        "blur" => [Dot(6.2, 0.22), Dot(4.6, 0.3), Dot(2.9, 0.75)],
        "bar" => [Fill(1.8, 5.2, 12.4, 5.6, 1.2)],
        "secrets" =>
        [
            Lines([(2.9, 3.9), (13.1, 3.9)], [(12, 8), (13.1, 8)], [(2.9, 12.1), (9, 12.1)]), Fill(2.2, 6.2, 8.2, 3.6, 1.1),
        ],
        "flip" => [Lines([.. Enumerable.Range(0, 4).Select(Dash), [(5.6, 4.4), (5.6, 11.6), (1.7, 11.6), (5.6, 4.4)]]), new([s_corner])],
        _ => [],
    };

    /// <summary>In the middle of the square.</summary>
    /// <param name="width">In points.</param>
    public static IconPart Dot(double width) => Dot(width / 2, 1);

    // Shapes

    /// <summary>Lines with round ends.</summary>
    private static IconPart Lines(params (double X, double Y)[][] lines) =>
        new([.. lines.SelectMany(line => line.Zip(line.Skip(1), Stroke))]);

    /// <summary>A single line, as the shape that a round pen leaves.</summary>
    private static (double X, double Y)[] Stroke((double X, double Y) from, (double X, double Y) to)
    {
        var start = Math.Atan2(to.Y - from.Y, to.X - from.X) - Math.PI / 2;
        var around = Enumerable.Range(0, Corners / 2 + 1).Select(step => start + Math.PI * step / (Corners / 2)).ToList();
        return
        [
            .. around.Select(angle => (to.X + Half * Math.Cos(angle), to.Y + Half * Math.Sin(angle))),
            .. around.Select(angle => (from.X - Half * Math.Cos(angle), from.Y - Half * Math.Sin(angle))),
        ];
    }

    private static (double X, double Y)[] Curve(
        (double X, double Y) from, (double X, double Y) first, (double X, double Y) second, (double X, double Y) to) =>
    [
        .. Enumerable.Range(0, 13).Select(step =>
        {
            var at = step / 12.0;
            var (a, b, c, d) = ((1 - at) * (1 - at) * (1 - at), 3 * at * (1 - at) * (1 - at), 3 * at * at * (1 - at), at * at * at);
            return (a * from.X + b * first.X + c * second.X + d * to.X, a * from.Y + b * first.Y + c * second.Y + d * to.Y);
        }),
    ];

    private static IconPart Ring(double x, double y, double radius) => Frame(x - radius, y - radius, 2 * radius, 2 * radius, radius);

    /// <summary>A line inside of the edge.</summary>
    private static IconPart Frame(double left, double top, double width, double height, double radius)
    {
        const double line = 2 * Half;
        var inner = Rounded(left + line, top + line, width - 2 * line, height - 2 * line, Math.Max(radius - line, 0));
        return new IconPart([Rounded(left, top, width, height, radius), [.. Enumerable.Reverse(inner)]]);
    }

    private static IconPart Fill(double left, double top, double width, double height, double radius, double opacity = 1) =>
        new([Rounded(left, top, width, height, radius)], opacity);

    private static IconPart Dot(double radius, double opacity) =>
        Fill(Side / 2 - radius, Side / 2 - radius, 2 * radius, 2 * radius, radius, opacity);

    private static IconPart Dots(params (double X, double Y, double Radius)[] dots) => new(
        [.. dots.Select(dot => Rounded(dot.X - dot.Radius, dot.Y - dot.Radius, 2 * dot.Radius, 2 * dot.Radius, dot.Radius))]);

    private static IconPart Words(string letters, double size) => new([]) { Letters = letters, LetterSize = size };

    private static (double X, double Y)[] Ray(int step)
    {
        var (sine, cosine) = Math.SinCos(step * Math.PI / 4);
        return [(8 + 5 * cosine, 8 + 5 * sine), (8 + 6.6 * cosine, 8 + 6.6 * sine)];
    }

    private static (double X, double Y)[] Dash(int step) => [(7.8, 2.6 + step * 3.3), (7.8, 3.9 + step * 3.3)];

    private static IconPart Pixel(int index)
    {
        double[] shares = [1, 0.45, 0.8, 0.35, 0.9, 0.5, 0.7, 0.4, 1];
        return Fill(2.3 + index % 3 * 4, 2.3 + index / 3 * 4, 3.4, 3.4, 0.7, shares[index]);
    }

    /// <param name="left">Where a line of this length begins.</param>
    private static IconPart Paragraph(Func<double, double> left)
    {
        double[] lengths = [10.4, 6.4, 8.6];
        return Lines([.. lengths.Select((length, index) =>
        {
            var height = 4.3 + 3.7 * index;
            return new[] { (left(length), height), (left(length) + length, height) };
        })]);
    }

    /// <summary>A rectangle with round corners, or a circle when there is nothing else of it.</summary>
    private static (double X, double Y)[] Rounded(double left, double top, double width, double height, double radius)
    {
        (double X, double Y)[] middles =
        [
            (left + width - radius, top + height - radius), (left + radius, top + height - radius), (left + radius, top + radius),
            (left + width - radius, top + radius),
        ];
        const int steps = Corners / 4;
        return
        [
            .. middles.SelectMany((middle, corner) => Enumerable.Range(0, steps + 1).Select(step =>
            {
                var (sine, cosine) = Math.SinCos((corner + (double)step / steps) * Math.PI / 2);
                return (middle.X + radius * cosine, middle.Y + radius * sine);
            })),
        ];
    }
}
