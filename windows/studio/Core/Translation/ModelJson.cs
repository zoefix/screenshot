using System.Buffers;
using System.Text;
using System.Text.Json;

namespace Screenshot.Studio.Translation;

/// <summary>Models and the way to them as JSON, which is the same in messages, in settings and for the core.</summary>
internal static class ModelJson
{
    // Reading. Whatever is missing or has another type is an exception, as in the messages.

    public static ModelCheck ReadCheck(JsonElement check) => new(
        [.. check.GetProperty("models").EnumerateArray().Select(ReadChoice)],
        Part(check, "problem") is { } problem ? ReadProblem(problem) : null,
        Part(check, "traits") is { } traits ? ReadTraits(traits) : null,
        Part(check, "seconds")?.GetDouble());

    public static ModelAccess ReadAccess(JsonElement access) => new(
        Word(access, "service"), Word(access, "protocol"), Word(access, "endpoint"), ReadChoice(access.GetProperty("model")),
        ReadOptions(access.GetProperty("options")), Word(access, "key"));

    public static ModelChoice ReadChoice(JsonElement model) => new(
        Word(model, "id"), Word(model, "name"), Part(model, "traits") is { } traits ? ReadTraits(traits) : ModelTraits.Unknown);

    public static ModelTraits ReadTraits(JsonElement traits) => new(
        Part(traits, "sees")?.GetBoolean(),
        Part(traits, "efforts") is { } efforts ? Words(efforts) : null,
        Part(traits, "without") is { } without ? Words(without) : []);

    /// <summary>Null for a text that is nothing of the kind.</summary>
    public static T? ReadText<T>(string text, Func<JsonElement, T> read)
        where T : class
    {
        if (text.Length == 0) return null;
        try
        {
            using var document = JsonDocument.Parse(text);
            return read(document.RootElement);
        }
        catch (Exception error) when (error is JsonException or KeyNotFoundException or InvalidOperationException or FormatException)
        {
            return null;
        }
    }

    /// <summary>A member that is there and that says something.</summary>
    public static JsonElement? Part(JsonElement whole, string name) =>
        whole.TryGetProperty(name, out var part) && part.ValueKind != JsonValueKind.Null ? part : null;

    public static string Word(JsonElement whole, string name) =>
        whole.GetProperty(name).GetString() ?? throw new FormatException("a text is missing");

    public static IReadOnlyList<string> Words(JsonElement list) =>
        [.. list.EnumerateArray().Select(one => one.GetString() ?? throw new FormatException("a text is missing"))];

    private static ModelProblem ReadProblem(JsonElement problem) => new(
        // There may be problems that this version does not know.
        ModelProblem.Names.Find(Word(problem, "type")) ?? ProblemKind.Other,
        Part(problem, "seconds")?.GetInt32(), Part(problem, "status")?.GetInt32() ?? 0);

    private static ModelOptions ReadOptions(JsonElement options) => new(
        Part(options, "effort")?.GetString(), Part(options, "temperature")?.GetDouble(), Part(options, "limit")?.GetInt32(),
        options.GetProperty("sendsPicture").GetBoolean(), Word(options, "extras"));

    // Writing

    public static string Text(Action<Utf8JsonWriter> write)
    {
        var text = new ArrayBufferWriter<byte>(256);
        using (var writer = new Utf8JsonWriter(text)) write(writer);
        return Encoding.UTF8.GetString(text.WrittenSpan);
    }

    public static void Write(Utf8JsonWriter writer, ModelAccess access)
    {
        writer.WriteStartObject();
        writer.WriteString("service", access.Service);
        writer.WriteString("protocol", access.Protocol);
        writer.WriteString("endpoint", access.Endpoint);
        writer.WritePropertyName("model");
        Write(writer, access.Model);
        writer.WritePropertyName("options");
        Write(writer, access.Options);
        writer.WriteString("key", access.Key);
        writer.WriteEndObject();
    }

    public static void Write(Utf8JsonWriter writer, ModelChoice model)
    {
        writer.WriteStartObject();
        writer.WriteString("id", model.Id);
        writer.WriteString("name", model.Name);
        writer.WriteStartObject("traits");
        // What nobody knows is not there at all.
        if (model.Traits.Sees is { } sees) writer.WriteBoolean("sees", sees);
        if (model.Traits.Efforts is { } efforts) WriteWords(writer, "efforts", efforts);
        WriteWords(writer, "without", model.Traits.Without);
        writer.WriteEndObject();
        writer.WriteEndObject();
    }

    private static void Write(Utf8JsonWriter writer, ModelOptions options)
    {
        writer.WriteStartObject();
        writer.WriteString("effort", options.Effort);
        WriteNumber(writer, "temperature", options.Temperature);
        WriteNumber(writer, "limit", options.Limit);
        writer.WriteBoolean("sendsPicture", options.SendsPicture);
        writer.WriteString("extras", options.Extras);
        writer.WriteEndObject();
    }

    /// <summary>A whole number has no point, because the other side reads some of them as such.</summary>
    private static void WriteNumber(Utf8JsonWriter writer, string name, double? value)
    {
        if (value is { } number) writer.WriteNumber(name, number);
        else writer.WriteNull(name);
    }

    private static void WriteWords(Utf8JsonWriter writer, string name, IReadOnlyList<string> words)
    {
        writer.WriteStartArray(name);
        foreach (var word in words) writer.WriteStringValue(word);
        writer.WriteEndArray();
    }
}
