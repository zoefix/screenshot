using System.Buffers;
using System.Text.Json;
using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Movies;

/// <summary>Writes the requests the way that the other program reads them.</summary>
public static class ExportWriter
{
    /// <summary>One line, with its end.</summary>
    public static byte[] Write(ToExport message)
    {
        var line = new ArrayBufferWriter<byte>(512);
        using (var writer = new Utf8JsonWriter(line))
        {
            writer.WriteStartObject();
            Write(writer, message);
            writer.WriteEndObject();
        }
        line.Write("\n"u8);
        return line.WrittenSpan.ToArray();
    }

    private static void Write(Utf8JsonWriter writer, ToExport message)
    {
        switch (message)
        {
            case ToExport.Open open:
                writer.WriteString("type", "open");
                writer.WriteString("source", open.Source);
                WriteNumbers(writer, "strip", open.Strip.Count, open.Strip.Width, open.Strip.Height);
                break;
            case ToExport.Export export:
                writer.WriteString("type", "export");
                writer.WriteString("source", export.Source);
                writer.WriteString("target", export.Target);
                WriteJob(writer, export.Job);
                writer.WriteString("picture", export.Picture);
                break;
            case ToExport.Estimate estimate:
                writer.WriteString("type", "estimate");
                writer.WriteString("source", estimate.Source);
                WriteJob(writer, estimate.Job);
                writer.WriteString("picture", estimate.Picture);
                break;
            case ToExport.Cancel:
                writer.WriteString("type", "cancel");
                break;
            default:
                throw new ArgumentOutOfRangeException(nameof(message), message, null);
        }
    }

    private static void WriteJob(Utf8JsonWriter writer, MovieJob job)
    {
        writer.WriteStartObject("job");
        WriteNumber(writer, "start", job.Start);
        WriteNumber(writer, "end", job.End);
        if (job.Crop is { } crop) WriteNumbers(writer, "crop", crop.Left, crop.Top, crop.Width, crop.Height);
        else writer.WriteNull("crop");
        writer.WriteNumber("speed", job.Speed);
        writer.WriteStartArray("volumes");
        foreach (var volume in job.Volumes) writer.WriteNumberValue(volume);
        writer.WriteEndArray();
        writer.WriteString("format", MovieFormats.Names.Of(job.Format));
        WriteWhole(writer, "width", job.Width);
        WriteWhole(writer, "rate", job.Rate);
        writer.WriteNumber("quality", job.Quality);
        WriteWhole(writer, "largestSize", job.LargestSize);
        if (job.Look is { } look) WriteLook(writer, look);
        else writer.WriteNull("look");
        writer.WriteNumber("scale", job.Scale);
        writer.WriteEndObject();
    }

    // As in windows/output/src/look.rs, where the names are written in another way

    private static void WriteLook(Utf8JsonWriter writer, OutputLook look)
    {
        writer.WriteStartObject("look");
        writer.WriteNumber("corner_radius", look.CornerRadius);
        if (look.Shadow is { } shadow)
        {
            writer.WriteStartObject("shadow");
            writer.WriteNumber("sigma", shadow.Sigma);
            writer.WriteNumber("offset_y", shadow.OffsetY);
            writer.WriteNumber("opacity", shadow.Opacity);
            writer.WriteEndObject();
        }
        else
        {
            writer.WriteNull("shadow");
        }
        WriteBackdrop(writer, look.Backdrop);
        writer.WriteStartObject("padding");
        writer.WriteNumber("top", look.Room.Top);
        writer.WriteNumber("left", look.Room.Left);
        writer.WriteNumber("bottom", look.Room.Bottom);
        writer.WriteNumber("right", look.Room.Right);
        writer.WriteEndObject();
        WriteNumber(writer, "ratio", look.Ratio);
        writer.WriteString("watermark", look.Watermark);
        writer.WriteEndObject();
    }

    private static void WriteBackdrop(Utf8JsonWriter writer, Backdrop? backdrop)
    {
        switch (backdrop)
        {
            case null:
                writer.WriteNull("backdrop");
                break;
            case Backdrop.Colors colors:
                writer.WriteStartObject("backdrop");
                writer.WriteStartObject("Colors");
                writer.WriteStartArray("stops");
                WriteStop(writer, 0, colors.First);
                if (!colors.IsPlain)
                {
                    WriteStop(writer, Backdrop.Colors.MiddlePosition, colors.Middle);
                    WriteStop(writer, 1, colors.Last);
                }
                writer.WriteEndArray();
                writer.WriteNumber("angle", colors.IsPlain ? 0 : Backdrop.Colors.Angle);
                writer.WriteEndObject();
                writer.WriteEndObject();
                break;
            // Which one it is comes next to the job.
            default:
                writer.WriteString("backdrop", "Picture");
                break;
        }
    }

    private static void WriteStop(Utf8JsonWriter writer, double position, Rgb color)
    {
        writer.WriteStartObject();
        writer.WriteNumber("position", position);
        writer.WriteNumber("color", color.Red << 16 | color.Green << 8 | color.Blue);
        writer.WriteEndObject();
    }

    private static void WriteNumber(Utf8JsonWriter writer, string name, double? value)
    {
        if (value is { } number) writer.WriteNumber(name, number);
        else writer.WriteNull(name);
    }

    private static void WriteWhole(Utf8JsonWriter writer, string name, long? value)
    {
        if (value is { } number) writer.WriteNumber(name, number);
        else writer.WriteNull(name);
    }

    private static void WriteNumbers(Utf8JsonWriter writer, string name, params ReadOnlySpan<int> numbers)
    {
        writer.WriteStartArray(name);
        foreach (var number in numbers) writer.WriteNumberValue(number);
        writer.WriteEndArray();
    }
}
