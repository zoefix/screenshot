using System.Runtime.InteropServices;
using System.Text.Json;

namespace Screenshot.Studio.Bridging;

/// <summary>
/// The Rust crates that the windows need, behind screenshot_bridge.dll. There is one function for everything. It takes a question and gives
/// an answer, both as JSON (windows/bridge/src/lib.rs). Any thread may ask, and nothing is remembered between two questions.
/// </summary>
internal static unsafe partial class Bridge
{
    private const string Library = "screenshot_bridge";

    /// <param name="write">Writes the question, which is a single object.</param>
    /// <returns>The answer itself.</returns>
    /// <exception cref="BridgeException">There is none.</exception>
    public static JsonElement Ask(Action<Utf8JsonWriter> write)
    {
        using var question = new MemoryStream();
        using (var writer = new Utf8JsonWriter(question)) write(writer);
        using var document = JsonDocument.Parse(Ask(question.GetBuffer().AsSpan(0, (int)question.Length)));
        if (document.RootElement.TryGetProperty("answer", out var answer)) return answer.Clone();
        var problem = document.RootElement.TryGetProperty("problem", out var reason) ? reason.GetString() : null;
        throw new BridgeException(problem ?? "nonsense");
    }

    private static byte[] Ask(ReadOnlySpan<byte> question)
    {
        byte* reply;
        nuint length;
        uint status;
        fixed (byte* start = question) status = screenshot_bridge_ask(start, (nuint)question.Length, &reply, &length);
        if (status != 0) throw new BridgeException("refused");
        try
        {
            return new ReadOnlySpan<byte>(reply, checked((int)length)).ToArray();
        }
        finally
        {
            screenshot_bridge_free(reply, length);
        }
    }

    [LibraryImport(Library)]
    private static partial uint screenshot_bridge_ask(byte* question, nuint length, byte** reply, nuint* replyLength);

    [LibraryImport(Library)]
    private static partial void screenshot_bridge_free(byte* reply, nuint length);
}

/// <summary>Why there is no answer. The reasons are those of windows/bridge/src/reply.rs, and say nothing about names of files.</summary>
public sealed class BridgeException(string problem) : Exception($"the library says: {problem}")
{
    public string Problem => problem;
}
