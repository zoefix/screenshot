using System.Globalization;
using System.Text.Json;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;

namespace Screenshot.Studio.Messages;

public static class MessageReader
{
    /// <summary>In bytes. No message is longer. What is comes from somewhere else.</summary>
    public const int Longest = 8 << 20;

    /// <summary>Null for a line that makes no sense. The next one may be all right again.</summary>
    public static ToStudio? Read(ReadOnlyMemory<byte> line)
    {
        try
        {
            using var document = JsonDocument.Parse(line);
            return Read(document.RootElement);
        }
        // A member is missing, or it has another type.
        catch (Exception error) when (error is JsonException or KeyNotFoundException or InvalidOperationException or FormatException)
        {
            return null;
        }
    }

    private static ToStudio? Read(JsonElement message) => Text(message, "type") switch
    {
        "about" => new ToStudio.About(
            Text(message, "version"), Text(message, "saveFolder"), Text(message, "backdrops"), TextOrNull(message, "wallpaper"),
            Text(message, "history")),
        "settings" => new ToStudio.Settings(Values(message.GetProperty("values"))),
        "show" => Window(Text(message, "window")) is { } window
            ? new ToStudio.Show(
                window, TextOrNull(message, "pane") is { } pane ? PaneNamed(pane) : null, TextOrNull(message, "capture"),
                TextOrNull(message, "movie"))
            : null,
        "taken-keys" => new ToStudio.TakenKeys(Texts(message, "names")),
        "update" => State(message) is { } state ? new ToStudio.Update(state) : null,
        // One that this version does not know cannot be chosen anyway.
        "formats" => new ToStudio.Formats(
            [.. Texts(message, "names").Select(Choices.Formats.Find).OfType<ImageFormat>()]),
        "problem" => new ToStudio.Problem(Text(message, "problem")),
        "tried" => new ToStudio.Tried(),
        "used" => CaptureActions.Names.Find(Text(message, "action")) is { } action
            ? new ToStudio.Used(Texts(message, "captures"), action, Texts(message, "files"))
            : null,
        "model-key" => new ToStudio.ModelKey(
            message.GetProperty("id").GetUInt32(), message.GetProperty("isKept").GetBoolean(),
            message.GetProperty("check") is { ValueKind: JsonValueKind.Object } check ? ModelJson.ReadCheck(check) : null),
        "assistants" => new ToStudio.Assistants([.. message.GetProperty("reports").EnumerateArray().Select(AssistantReport.Read)]),
        "close" => new ToStudio.Close(),
        _ => null,
    };

    private static Dictionary<string, object?> Values(JsonElement values)
    {
        var read = new Dictionary<string, object?>();
        foreach (var value in values.EnumerateObject())
        {
            switch (value.Value.ValueKind)
            {
                case JsonValueKind.Null: read[value.Name] = null; break;
                case JsonValueKind.True: read[value.Name] = true; break;
                case JsonValueKind.False: read[value.Name] = false; break;
                case JsonValueKind.Number: read[value.Name] = value.Value.GetDouble(); break;
                case JsonValueKind.String: read[value.Name] = Text(value.Value); break;
                // Lists and objects belong to the other program.
                default: break;
            }
        }
        return read;
    }

    private static UpdateState? State(JsonElement message) => Text(message, "state") switch
    {
        "unknown" => new UpdateState.Unknown(),
        "checking" => new UpdateState.Checking(),
        "current" => new UpdateState.Current(),
        "available" => new UpdateState.Available(News(message.GetProperty("news"))),
        "loading" => new UpdateState.Loading(News(message.GetProperty("news")), Math.Clamp(message.GetProperty("share").GetDouble(), 0, 1)),
        "installing" => new UpdateState.Installing(News(message.GetProperty("news"))),
        "failed" => new UpdateState.Failed(NewsOrNull(message), Text(message, "problem")),
        _ => null,
    };

    private static News? NewsOrNull(JsonElement message) =>
        message.TryGetProperty("news", out var news) && news.ValueKind == JsonValueKind.Object ? News(news) : null;

    private static News News(JsonElement news) => new(
        Text(news, "version"), Text(news, "title"), Text(news, "notes"), Text(news, "page"),
        Date(TextOrNull(news, "publishedAt")), news.GetProperty("size").GetInt64());

    private static DateTimeOffset? Date(string? text) =>
        DateTimeOffset.TryParse(text, CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal, out var date) ? date : null;

    private static WindowKind? Window(string name) => name switch
    {
        "settings" => WindowKind.Settings,
        "guide" => WindowKind.Guide,
        "update" => WindowKind.Update,
        "history" => WindowKind.History,
        "editor" => WindowKind.Editor,
        "movie" => WindowKind.Movie,
        _ => null,
    };

    private static Pane? PaneNamed(string name) => name switch
    {
        "general" => Pane.General,
        "shortcuts" => Pane.Shortcuts,
        "capture" => Pane.Capture,
        "style" => Pane.Style,
        "recording" => Pane.Recording,
        "translation" => Pane.Translation,
        "privacy" => Pane.Privacy,
        "about" => Pane.About,
        _ => null,
    };

    private static string Text(JsonElement message, string name) => Text(message.GetProperty(name));

    private static string Text(JsonElement value) => value.GetString() ?? throw new FormatException("a text is missing");

    private static IReadOnlyList<string> Texts(JsonElement message, string name) =>
        [.. message.GetProperty(name).EnumerateArray().Select(Text)];

    private static string? TextOrNull(JsonElement message, string name) =>
        message.TryGetProperty(name, out var value) ? value.GetString() : null;
}
