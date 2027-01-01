using System.Text.Json;
using Screenshot.Studio.Reading;

namespace Screenshot.Studio.Pictures;

/// <summary>Knows at once what is written in the sample captures. Nobody can see that in the pictures, where every line is a bar.</summary>
internal sealed class SampleReader : ICaptureReader
{
    /// <summary>Of the capture with the text, in points, like everything below.</summary>
    private const double Width = 960;
    private const double Height = 640;

    /// <summary>Where the lines of <see cref="SampleScenes.Page"/> begin, and how long the longest of them is.</summary>
    private const double Left = Width * 0.08;
    private const double Longest = Width * 0.5;

    /// <summary>Compared with the longest, in turns.</summary>
    private static readonly double[] s_lengths = [0.97, 0.9, 1, 0.84, 0.94, 0.58];

    /// <summary>A place in the first line below the headline, and one three lines further down.</summary>
    public static ((double X, double Y) From, (double X, double Y) To) Part { get; } =
        (Pixel(Left + Longest * 0.3, 157), Pixel(Left + Longest * 0.62, 187));

    public Task<PictureWords> Read(string id, CancellationToken token) => Task.FromResult(PictureWords.Of(writer =>
    {
        writer.WriteStartObject();
        writer.WriteNumber("width", (int)(Width * SampleCaptures.Scale));
        writer.WriteNumber("height", (int)(Height * SampleCaptures.Scale));
        writer.WriteNumber("scale", SampleCaptures.Scale);
        writer.WriteStartArray("lines");
        if (id == SampleCaptures.Marked) WritePage(writer);
        writer.WriteEndArray();
        writer.WriteStartArray("codes");
        writer.WriteEndArray();
        writer.WriteEndObject();
    }));

    private static (double X, double Y) Pixel(double x, double y) => (x * SampleCaptures.Scale, y * SampleCaptures.Scale);

    private static void WritePage(Utf8JsonWriter writer)
    {
        WriteLine(writer, "Getting started with Aurora", 114, Longest * 0.82, 24);
        for (var line = 0; line < 3; line++) WriteLine(writer, "A few words about what there is to see", 152 + line * 15, Length(line), 10);
        for (var line = 0; line < 22; line++) WriteLine(writer, "And then it goes on for a while", 284 + line * 15, Length(line), 10);

        static double Length(int line) => Longest * s_lengths[line % s_lengths.Length];
    }

    /// <summary>All letters are equally wide.</summary>
    private static void WriteLine(Utf8JsonWriter writer, string text, double top, double width, double height)
    {
        var ((x, y), (wide, high)) = (Pixel(Left, top), Pixel(width, height));
        writer.WriteStartObject();
        writer.WriteString("text", text);
        writer.WriteNumber("confidence", 1);
        writer.WriteStartObject("area");
        writer.WriteNumber("x", x);
        writer.WriteNumber("y", y);
        writer.WriteNumber("width", wide);
        writer.WriteNumber("height", high);
        writer.WriteEndObject();
        writer.WriteStartArray("letters");
        for (var letter = 0; letter < text.Length; letter++)
        {
            writer.WriteStartArray();
            writer.WriteNumberValue(x + wide * letter / text.Length);
            writer.WriteNumberValue(x + wide * (letter + 1) / text.Length);
            writer.WriteEndArray();
        }
        writer.WriteEndArray();
        writer.WriteEndObject();
    }
}
