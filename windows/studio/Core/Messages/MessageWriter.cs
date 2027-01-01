using System.Buffers;
using System.Text.Json;

namespace Screenshot.Studio.Messages;

public static class MessageWriter
{
    /// <summary>One line, with its end.</summary>
    public static byte[] Write(FromStudio message)
    {
        var line = new ArrayBufferWriter<byte>(256);
        using (var writer = new Utf8JsonWriter(line))
        {
            writer.WriteStartObject();
            Write(writer, message);
            writer.WriteEndObject();
        }
        line.Write("\n"u8);
        return line.WrittenSpan.ToArray();
    }

    private static void Write(Utf8JsonWriter writer, FromStudio message)
    {
        switch (message)
        {
            case FromStudio.Change change:
                writer.WriteString("type", "change");
                writer.WriteString("name", change.Name);
                writer.WritePropertyName("value");
                WriteValue(writer, change.Value);
                break;
            case FromStudio.PauseKeys pause:
                writer.WriteString("type", "pause-keys");
                writer.WriteBoolean("isPaused", pause.IsPaused);
                break;
            case FromStudio.AddBackdrop add:
                writer.WriteString("type", "add-backdrop");
                writer.WriteString("path", add.Path);
                break;
            case FromStudio.Capture:
                writer.WriteString("type", "capture");
                break;
            case FromStudio.GuideDone:
                writer.WriteString("type", "guide-done");
                break;
            case FromStudio.CheckForUpdates:
                writer.WriteString("type", "check-for-updates");
                break;
            case FromStudio.InstallUpdate:
                writer.WriteString("type", "install-update");
                break;
            case FromStudio.SkipVersion skip:
                writer.WriteString("type", "skip-version");
                writer.WriteString("version", skip.Version);
                break;
            default:
                throw new ArgumentOutOfRangeException(nameof(message), message, null);
        }
    }

    private static void WriteValue(Utf8JsonWriter writer, object? value)
    {
        switch (value)
        {
            case null: writer.WriteNullValue(); break;
            case bool flag: writer.WriteBooleanValue(flag); break;
            // A whole number has no point, because the other side reads some of them as such.
            case double number: writer.WriteNumberValue(number); break;
            case string text: writer.WriteStringValue(text); break;
            default: throw new ArgumentOutOfRangeException(nameof(value), value, "no setting has such a value");
        }
    }
}
