using System.Runtime.InteropServices;
using System.Text.Json;

namespace Screenshot.Studio.Bridging;

/// <summary>
/// The text in a picture, which stays in the library for as long as somebody works with it (windows/bridge/src/reading.rs). It has a
/// handle of its own, so nobody can close it while another thread still waits for it.
/// </summary>
internal static unsafe partial class Bridge
{
    /// <summary>Has a picture read. Takes as long as it takes to open the picture, and reading goes on after that.</summary>
    /// <param name="write">Writes what to open, which is a single object.</param>
    /// <exception cref="BridgeException">There is no such picture.</exception>
    public static TextHandle OpenText(Action<Utf8JsonWriter> write)
    {
        using var question = Written(write);
        nint text;
        byte* reply;
        nuint length;
        uint status;
        fixed (byte* start = question.GetBuffer())
        {
            status = screenshot_text_open(start, (nuint)question.Length, &text, &reply, &length);
        }
        // From here on it is closed, whatever happens.
        var handle = new TextHandle(status == 0 ? text : 0);
        try
        {
            Taken(status, reply, length);
            return handle;
        }
        catch
        {
            handle.Dispose();
            throw;
        }
    }

    /// <summary>Asks about a text. Any thread may do that.</summary>
    /// <param name="write">Writes what belongs to the question, if there is anything.</param>
    /// <exception cref="BridgeException">There is no answer.</exception>
    public static JsonElement AskText(TextHandle text, string call, Action<Utf8JsonWriter>? write = null)
    {
        using var question = Written(writer =>
        {
            writer.WriteStartObject();
            writer.WriteString("call", call);
            write?.Invoke(writer);
            writer.WriteEndObject();
        });
        byte* reply;
        nuint length;
        uint status;
        fixed (byte* start = question.GetBuffer())
        {
            status = screenshot_text_ask(text, start, (nuint)question.Length, &reply, &length);
        }
        return Taken(status, reply, length);
    }

    /// <summary>Nobody needs the text any more. Whoever waits for it hears that there is none.</summary>
    public static void StopText(TextHandle text) => screenshot_text_stop(text);

    private static MemoryStream Written(Action<Utf8JsonWriter> write)
    {
        var question = new MemoryStream();
        using var writer = new Utf8JsonWriter(question);
        write(writer);
        writer.Flush();
        return question;
    }

    /// <summary>What an answer says. Its bytes go back to the library.</summary>
    private static JsonElement Taken(uint status, byte* reply, nuint length)
    {
        if (status != 0) throw new BridgeException("refused");
        try
        {
            using var document = JsonDocument.Parse(new ReadOnlySpan<byte>(reply, checked((int)length)).ToArray());
            if (document.RootElement.TryGetProperty("answer", out var answer)) return answer.Clone();
            var problem = document.RootElement.TryGetProperty("problem", out var reason) ? reason.GetString() : null;
            throw new BridgeException(problem ?? "nonsense");
        }
        finally
        {
            screenshot_bridge_free(reply, length);
        }
    }

    [LibraryImport(Library)]
    private static partial uint screenshot_text_open(byte* question, nuint length, nint* text, byte** reply, nuint* replyLength);

    [LibraryImport(Library)]
    private static partial uint screenshot_text_ask(TextHandle text, byte* question, nuint length, byte** reply, nuint* replyLength);

    [LibraryImport(Library)]
    private static partial void screenshot_text_stop(TextHandle text);

    [LibraryImport(Library)]
    private static partial void screenshot_text_close(nint text);

    /// <summary>Stands for a text in the library, and gives it back.</summary>
    internal sealed class TextHandle : SafeHandle
    {
        public TextHandle(nint text)
            : base(0, ownsHandle: true) => SetHandle(text);

        public override bool IsInvalid => handle == 0;

        protected override bool ReleaseHandle()
        {
            screenshot_text_close(handle);
            return true;
        }
    }
}
