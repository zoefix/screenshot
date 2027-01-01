using System.Globalization;
using System.Text.Json;
using Screenshot.Studio.Bridging;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.History;

/// <summary>The captures in a folder. Any thread may use it, and everything takes a moment.</summary>
public interface ICaptureStore
{
    /// <summary>All captures, the newest first.</summary>
    IReadOnlyList<CaptureEntry> Entries();

    /// <summary>Null when it is gone.</summary>
    CaptureEntry? Entry(string id);

    /// <summary>Null when it is gone.</summary>
    CaptureFiles? Files(string id);

    /// <summary>It is fine if some of them are gone already.</summary>
    /// <returns>False when something was left.</returns>
    bool Remove(IReadOnlyCollection<string> ids);

    /// <returns>False when something was left.</returns>
    bool RemoveAll();

    /// <summary>How many captures <see cref="Clean"/> would delete now. 0 stands for no limit.</summary>
    int CountOutdated(int days, int gigabytes);

    /// <summary>Deletes captures that are too old, and then the oldest ones until the others fit.</summary>
    void Clean(int days, int gigabytes);

    /// <summary>The bytes that all captures take up.</summary>
    long Size();
}

/// <summary>The captures on this computer. The rules about them are those of the core that all platforms share.</summary>
/// <param name="root">The folder, which does not have to be there yet.</param>
public sealed class CaptureStore(string root) : ICaptureStore
{
    public IReadOnlyList<CaptureEntry> Entries() => [.. Ask("entries").EnumerateArray().Select(Read).OfType<CaptureEntry>()];

    public CaptureEntry? Entry(string id) => Read(Ask("entry", writer => writer.WriteString("id", id)));

    public CaptureFiles? Files(string id)
    {
        try
        {
            var files = Ask("files", writer => writer.WriteString("id", id));
            return new CaptureFiles(
                files.GetProperty("image").GetString()!, files.GetProperty("preview").GetString(), files.GetProperty("marks").GetString(),
                files.GetProperty("width").GetInt32(), files.GetProperty("height").GetInt32());
        }
        catch (BridgeException error) when (error.Problem == "missing")
        {
            return null;
        }
    }

    public bool Remove(IReadOnlyCollection<string> ids) => IsDone(() => Ask("remove", writer =>
    {
        writer.WriteStartArray("ids");
        foreach (var id in ids) writer.WriteStringValue(id);
        writer.WriteEndArray();
    }));

    public bool RemoveAll() => IsDone(() => Ask("remove-all"));

    public int CountOutdated(int days, int gigabytes) => Ask("outdated", Limits(days, gigabytes)).GetArrayLength();

    public void Clean(int days, int gigabytes) => Ask("clean", Limits(days, gigabytes));

    public long Size() => Ask("size").GetInt64();

    /// <summary>Null for something that only a newer version of the app knows.</summary>
    internal static CaptureEntry? Read(JsonElement entry)
    {
        if (entry.ValueKind != JsonValueKind.Object) return null;
        if (CaptureKinds.Names.Find(Text(entry, "kind")) is not { } kind) return null;
        if (Choices.Styles.Find(Text(entry, "style")) is not { } style) return null;
        const DateTimeStyles universal = DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal;
        if (!DateTimeOffset.TryParse(Text(entry, "date"), CultureInfo.InvariantCulture, universal, out var date)) return null;
        return new CaptureEntry(
            Text(entry, "id")!, date, kind, entry.GetProperty("width").GetInt32(), entry.GetProperty("height").GetInt32(),
            entry.GetProperty("scale").GetDouble(), style)
        {
            App = Text(entry, "appName"), IsShaped = Flag(entry, "isShaped"), HasMarks = Flag(entry, "hasMarks"),
            Text = Text(entry, "text"), IsTemporary = Flag(entry, "isTemporary"),
        };
    }

    private static string? Text(JsonElement entry, string name) =>
        entry.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

    private static bool Flag(JsonElement entry, string name) =>
        entry.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.True;

    private static Action<Utf8JsonWriter> Limits(int days, int gigabytes) => writer =>
    {
        writer.WriteNumber("days", days);
        writer.WriteNumber("gigabytes", gigabytes);
    };

    private static bool IsDone(Action ask)
    {
        try
        {
            ask();
            return true;
        }
        catch (BridgeException)
        {
            return false;
        }
    }

    private JsonElement Ask(string call, Action<Utf8JsonWriter>? write = null) => Bridge.Ask(writer =>
    {
        writer.WriteStartObject();
        writer.WriteStartObject("history");
        writer.WriteString("call", call);
        writer.WriteString("root", root);
        write?.Invoke(writer);
        writer.WriteEndObject();
        writer.WriteEndObject();
    });
}
