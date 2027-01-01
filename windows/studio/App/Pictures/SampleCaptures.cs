using System.Text.Json;
using Screenshot.Studio.History;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Pictures;

/// <summary>A history that somebody could have. It is written the way the other program does it, and read as usual.</summary>
internal static class SampleCaptures
{
    /// <summary>Pixels for each point.</summary>
    public const double Scale = 1.5;

    /// <summary>Of a preview, in pixels.</summary>
    private const double PreviewSide = 640;

    private const string Greeting = "Getting started with Aurora";

    private static readonly StyleSettings s_usual = new()
    {
        FollowsSystemCorners = true, Shadow = ShadowChoice.System, ShadowRoom = 28, Backdrop = BackdropChoice.Dawn, Padding = 56,
    };

    private static readonly Sample[] s_samples =
    [
        Window("Microsoft Edge", 960, 640, SampleScenes.Page(0x3B6CF6), "2026-12-31T15:26") with { HasMarks = true, Text = Greeting },
        Window("Excel", 900, 600, SampleScenes.Table, "2026-12-31T14:05"),
        Part("Aurora", 420, 210, SampleScenes.Question, "2026-12-31T13:50"),
        Window("Teams", 860, 620, SampleScenes.Chat, "2026-12-31T11:32"),
        Window("Visual Studio Code", 960, 640, SampleScenes.Code, "2026-12-31T10:50") with { Style = OutputStyle.Backdrop },
        Whole("2026-12-31T09:12"),

        Part("Photos", 900, 600, SampleScenes.Hills, "2026-12-30T18:40") with { Style = OutputStyle.Transparent },
        new("Microsoft Edge", CaptureKind.Long, 720, 3600, OutputStyle.Plain, SampleScenes.Article, "2026-12-30T16:22"),
        Window("Microsoft Edge", 1100, 700, SampleScenes.Page(0xB45FC9), "2026-12-30T16:20") with { Text = Greeting },
        Window("Aurora", 760, 560, SampleScenes.Page(0x1F9D8B), "2026-12-30T11:05") with { Style = OutputStyle.Backdrop },
        new(null, CaptureKind.Imported, 1200, 500, OutputStyle.Plain, SampleScenes.Hills, "2026-12-30T10:15"),

        Part("Excel", 640, 300, SampleScenes.Table, "2026-12-28T17:48"),
        Part("Teams", 560, 420, SampleScenes.Chat, "2026-12-28T15:31") with { HasMarks = true },
        Part("Visual Studio Code", 720, 260, SampleScenes.Code, "2026-12-28T10:02") with { Style = OutputStyle.Transparent },
        Window("Microsoft Edge", 960, 640, SampleScenes.Page(0xD9622B), "2026-12-28T09:30"),

        Window("Photos", 800, 800, SampleScenes.Hills, "2026-12-25T16:12"),
        Part("Photos", 600, 900, SampleScenes.Hills, "2026-12-25T16:10"),
        Whole("2026-12-25T08:44"),

        Window("Aurora", 960, 640, SampleScenes.Page(0xC2410C), "2026-11-14T14:27") with { HasMarks = true },
        Window("Excel", 1000, 560, SampleScenes.Table, "2026-11-14T13:03"),

        Window("Microsoft Edge", 960, 720, SampleScenes.Page(0x0F6CBD), "2025-12-20T19:35") with { Text = Greeting },
        Part("Teams", 480, 220, SampleScenes.Question, "2025-12-20T12:08"),
    ];

    /// <summary>When the pictures are taken, as far as anybody can see in them.</summary>
    public static TimeProvider Time { get; } = new StoppedClock(new DateTimeOffset(2026, 12, 31, 15, 30, 0, TimeSpan.Zero));

    /// <summary>One that somebody has drawn on.</summary>
    public static string Marked => IdOf(0);

    public static string Long => IdOf(7);

    /// <summary>Writes all of them into a folder.</summary>
    public static void Write(string folder) => Parallel.For(0, s_samples.Length, index =>
    {
        var sample = s_samples[index];
        var place = Directory.CreateDirectory(Path.Combine(folder, IdOf(index))).FullName;
        // Of a long image there is only the beginning in small.
        var height = sample.Kind == CaptureKind.Long ? sample.Width * 1.5 : sample.Height;
        var preview = Finish(sample, height, Math.Min(PreviewSide / Math.Max(sample.Width, height), Scale)).ToPng();
        File.WriteAllBytes(Path.Combine(place, "preview.png"), preview);
        // Only the editor ever looks at this one as long as there is a preview, and it opens a single one of them.
        var image = IdOf(index) == Marked ? Original(sample, sample.Height, Scale).ToPng() : preview;
        File.WriteAllBytes(Path.Combine(place, "image.png"), image);
        File.WriteAllBytes(Path.Combine(place, "entry.json"), Describe(sample, IdOf(index)));
    });

    /// <summary>Makes a capture what it was before somebody has drawn on it.</summary>
    /// <param name="folder">With all captures.</param>
    public static void Renew(string folder, string id)
    {
        var place = Path.Combine(folder, id);
        File.Delete(Path.Combine(place, "marks.json"));
        File.WriteAllBytes(Path.Combine(place, "entry.json"), Describe(SampleOf(id) with { HasMarks = false }, id));
    }

    /// <summary>The finished image in a file of its own, in a folder of its own.</summary>
    public static string Export(string id, string folder)
    {
        var sample = SampleOf(id);
        var place = Directory.CreateDirectory(Path.Combine(folder, Guid.NewGuid().ToString("N"))).FullName;
        var file = Path.Combine(place, "Screenshot.png");
        File.WriteAllBytes(file, Finish(sample, sample.Height, Scale).ToPng());
        return file;
    }

    private static Sample Window(string app, double width, double height, Action<Sketch, double, double> scene, string date) =>
        new(app, CaptureKind.Window, width, height, OutputStyle.Transparent, scene, date);

    private static Sample Part(string app, double width, double height, Action<Sketch, double, double> scene, string date) =>
        new(app, CaptureKind.Selection, width, height, OutputStyle.Plain, scene, date);

    private static Sample Whole(string date) => new(null, CaptureKind.Display, 1440, 900, OutputStyle.Plain, SampleScenes.Screen, date);

    private static string IdOf(int index) => $"5A3C7E10-0000-4000-8000-{index + 1:D12}";

    private static Sample SampleOf(string id) => s_samples[Enumerable.Range(0, s_samples.Length).First(index => IdOf(index) == id)];

    /// <summary>The pixels as they were on the screen.</summary>
    /// <param name="height">As much of it as there is to be, in points.</param>
    private static Sketch Original(Sample sample, double height, double scale)
    {
        var image = new Sketch(Pixels(sample.Width, scale), Pixels(height, scale), scale);
        sample.Scene(image, sample.Width, height);
        return image;
    }

    private static int Pixels(double points, double scale) => Math.Max((int)Math.Round(points * scale), 1);

    /// <summary>The image with everything around it that its style has.</summary>
    /// <param name="height">As much of it as there is to be, in points.</param>
    private static Sketch Finish(Sample sample, double height, double scale)
    {
        var (look, width) = (OutputLook.Of(s_usual, sample.Style), sample.Width);
        var (room, radius) = (look.RoomAround(width, height, scale), look.CornerRadiusFor(width, height));
        var image = Original(sample, height, scale);
        if (sample.HasMarks) SampleScenes.Marks(image, width, height);
        image.Round(radius);
        var (wide, high) = (width + room.Left + room.Right, height + room.Top + room.Bottom);
        var whole = new Sketch(Pixels(wide, scale), Pixels(high, scale), scale);
        if (look.Backdrop is Backdrop.Colors colors) whole.Slope(0, 0, wide, high, colors.First, colors.Last);
        if (look.Shadow is { } shadow) whole.Shade(room.Left, room.Top, width, height, radius, shadow);
        whole.Put(image, room.Left, room.Top);
        return whole;
    }

    private static byte[] Describe(Sample sample, string id)
    {
        using var file = new MemoryStream();
        using (var writer = new Utf8JsonWriter(file))
        {
            writer.WriteStartObject();
            writer.WriteString("id", id);
            writer.WriteString("date", $"{sample.Date}:00.000Z");
            writer.WriteString("kind", CaptureKinds.Names.Of(sample.Kind));
            if (sample.App is { } app) writer.WriteString("appName", app);
            writer.WriteNumber("width", (int)(sample.Width * Scale));
            writer.WriteNumber("height", (int)(sample.Height * Scale));
            writer.WriteNumber("scale", Scale);
            writer.WriteString("style", Choices.Styles.Of(sample.Style));
            writer.WriteBoolean("hasMarks", sample.HasMarks);
            if (sample.Text is { } text) writer.WriteString("text", text);
            writer.WriteEndObject();
        }
        return file.ToArray();
    }

    /// <param name="App">Null where no single program is to be seen.</param>
    /// <param name="Width">In points, like the height.</param>
    /// <param name="Date">To the minute, in UTC.</param>
    private sealed record Sample(
        string? App, CaptureKind Kind, double Width, double Height, OutputStyle Style, Action<Sketch, double, double> Scene, string Date)
    {
        public bool HasMarks { get; init; }

        /// <summary>What is written in it, for whoever looks for that.</summary>
        public string? Text { get; init; }
    }

    /// <summary>Where it is always the same time, and the same time zone.</summary>
    private sealed class StoppedClock(DateTimeOffset now) : TimeProvider
    {
        public override TimeZoneInfo LocalTimeZone => TimeZoneInfo.Utc;

        public override DateTimeOffset GetUtcNow() => now;
    }
}
