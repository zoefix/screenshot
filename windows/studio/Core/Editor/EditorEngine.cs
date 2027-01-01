using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.Win32.SafeHandles;
using Screenshot.Studio.Bridging;

namespace Screenshot.Studio.Editor;

/// <summary>The engine of the editor, which is a Rust crate behind screenshot_bridge.dll (windows/bridge/src/editor.rs).</summary>
public sealed class EditorEngine : IEditorEngine, IDisposable
{
    private readonly EditorHandle _handle;

    private EditorEngine(EditorHandle handle) => _handle = handle;

    /// <summary>Opens a capture, which takes a moment. Any thread may do that, and then the one that goes on with it owns it.</summary>
    /// <param name="root">The folder of the history.</param>
    /// <param name="styles">How the tools were used last.</param>
    /// <returns>Null when it is gone, or when nobody can read it.</returns>
    public static EditorEngine? Open(string root, string id, string styles)
    {
        var question = Json(writer =>
        {
            writer.WriteStartObject();
            writer.WriteString("root", root);
            writer.WriteString("id", id);
            writer.WriteString("styles", styles);
            writer.WriteEndObject();
        });
        return EditorLibrary.Open(question, out var handle) ? new EditorEngine(handle) : null;
    }

    /// <summary>Shows everything in a panel from now on.</summary>
    /// <param name="panel">The object behind a <c>SwapChainPanel</c>.</param>
    /// <param name="width">In pixels, like the height.</param>
    /// <param name="scale">Pixels for each length of the window.</param>
    public bool Attach(nint panel, int width, int height, double scale) =>
        EditorLibrary.screenshot_editor_attach(_handle, panel, (uint)width, (uint)height, (float)scale) == 0;

    public bool Resize(int width, int height, double scale) =>
        EditorLibrary.screenshot_editor_resize(_handle, (uint)width, (uint)height, (float)scale) == 0;

    /// <returns>False when the graphics card is gone. Then the capture has to be opened again.</returns>
    public bool Draw() => EditorLibrary.screenshot_editor_draw(_handle) == 0;

    /// <exception cref="BridgeException">The engine does not understand it.</exception>
    public EditorState Ask(EditorRequest request) => EditorState.Read(Ask(writer =>
    {
        writer.WriteStartObject();
        writer.WritePropertyName("edit");
        request.Write(writer);
        writer.WriteEndObject();
    }));

    public string Styles() => Ask(writer => writer.WriteStringValue("styles")).GetString() ?? "";

    public bool Finish() => EditorLibrary.screenshot_editor_finish(_handle) == 0;

    /// <summary>Waits until everything is written, so that nothing is lost when the program ends right after this.</summary>
    public void Dispose()
    {
        if (_handle.IsClosed) return;
        Finish();
        EditorLibrary.screenshot_editor_detach(_handle);
        _handle.Dispose();
    }

    private JsonElement Ask(Action<Utf8JsonWriter> write)
    {
        using var document = JsonDocument.Parse(EditorLibrary.Ask(_handle, Json(write)));
        if (document.RootElement.TryGetProperty("answer", out var answer)) return answer.Clone();
        throw new BridgeException(document.RootElement.TryGetProperty("problem", out var reason) ? reason.GetString()! : "nonsense");
    }

    private static byte[] Json(Action<Utf8JsonWriter> write)
    {
        using var json = new MemoryStream();
        using (var writer = new Utf8JsonWriter(json)) write(writer);
        return json.ToArray();
    }
}

/// <summary>A capture that is open. It stays so until the last call that uses it has come back.</summary>
internal sealed class EditorHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    public EditorHandle()
        : base(ownsHandle: true)
    {
    }

    protected override bool ReleaseHandle()
    {
        EditorLibrary.screenshot_editor_close(handle);
        return true;
    }
}

internal static unsafe partial class EditorLibrary
{
    private const string Library = "screenshot_bridge";

    public static bool Open(ReadOnlySpan<byte> question, out EditorHandle editor)
    {
        fixed (byte* start = question) return screenshot_editor_open(start, (nuint)question.Length, out editor) == 0 && !editor.IsInvalid;
    }

    /// <summary>The answer as JSON.</summary>
    public static byte[] Ask(EditorHandle editor, ReadOnlySpan<byte> question)
    {
        byte* reply;
        nuint length;
        uint status;
        fixed (byte* start = question) status = screenshot_editor_ask(editor, start, (nuint)question.Length, &reply, &length);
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
    public static partial uint screenshot_editor_attach(EditorHandle editor, nint panel, uint width, uint height, float scale);

    [LibraryImport(Library)]
    public static partial uint screenshot_editor_resize(EditorHandle editor, uint width, uint height, float scale);

    [LibraryImport(Library)]
    public static partial uint screenshot_editor_draw(EditorHandle editor);

    [LibraryImport(Library)]
    public static partial uint screenshot_editor_detach(EditorHandle editor);

    [LibraryImport(Library)]
    public static partial uint screenshot_editor_finish(EditorHandle editor);

    [LibraryImport(Library)]
    public static partial void screenshot_editor_close(nint editor);

    [LibraryImport(Library)]
    private static partial uint screenshot_editor_open(byte* question, nuint length, out EditorHandle editor);

    [LibraryImport(Library)]
    private static partial uint screenshot_editor_ask(EditorHandle editor, byte* question, nuint length, byte** reply, nuint* replyLength);

    [LibraryImport(Library)]
    private static partial void screenshot_bridge_free(byte* reply, nuint length);
}
