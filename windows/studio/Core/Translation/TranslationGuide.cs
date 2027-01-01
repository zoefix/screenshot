using System.Text.Json;
using Screenshot.Studio.Bridging;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>Where the settings lead, which the core finds out.</summary>
/// <param name="Access">Without the key.</param>
/// <param name="Host">The computer that gets everything. Null when the address is none.</param>
/// <param name="IsOnThisComputer">Nothing leaves it.</param>
public sealed record ModelWay(ModelAccess Access, string? Host, bool IsOnThisComputer);

/// <summary>Whether a text can be added to every request.</summary>
public enum ExtrasState
{
    Fine,

    /// <summary>It is no complete JSON object.</summary>
    Malformed,

    /// <summary>It changes something that is up to the app.</summary>
    Reserved,
}

/// <param name="Name">What is up to the app, if something is.</param>
public readonly record struct ExtrasCheck(ExtrasState State, string Name = "");

/// <summary>Asks the core about everybody who translates (windows/bridge/src/translation.rs).</summary>
/// <param name="country">The code of the user's, such as <c>TW</c>. Some services have an address for each part of the world.</param>
public sealed class TranslationGuide(string country)
{
    private TranslationFacts? _facts;

    public TranslationFacts Facts =>
        _facts ??= TranslationFacts.Read(Ask("facts", writer => writer.WriteString("country", country)));

    public ModelWay Way(string service, PreferenceModel preferences)
    {
        var answer = Ask("access", writer =>
        {
            writer.WriteString("service", service);
            writer.WriteString("country", country);
            writer.WriteStartObject("settings");
            foreach (var setting in TranslationKey.OfService(service).All) Write(writer, setting.Name, preferences.Raw(setting));
            writer.WriteEndObject();
        });
        return new ModelWay(
            ModelJson.ReadAccess(answer.GetProperty("access")), ModelJson.Part(answer, "host")?.GetString(),
            answer.GetProperty("isOnThisComputer").GetBoolean());
    }

    /// <summary>What the name of a model alone says about it, for one that its service has not listed.</summary>
    public static ModelTraits Traits(ModelAccess access)
    {
        try
        {
            return ModelJson.ReadTraits(Ask("traits", writer =>
            {
                writer.WritePropertyName("access");
                ModelJson.Write(writer, access);
            }));
        }
        // Then it is a model that nobody knows anything about, until somebody tests it.
        catch (BridgeException)
        {
            return ModelTraits.Unknown;
        }
    }

    public static ExtrasCheck Check(string extras)
    {
        var answer = Ask("extras", writer => writer.WriteString("text", extras));
        return answer.GetProperty("state").GetString() switch
        {
            "fine" => new ExtrasCheck(ExtrasState.Fine),
            "reserved" => new ExtrasCheck(ExtrasState.Reserved, ModelJson.Word(answer, "name")),
            _ => new ExtrasCheck(ExtrasState.Malformed),
        };
    }

    /// <param name="write">Writes what belongs to the question.</param>
    internal static JsonElement Ask(string call, Action<Utf8JsonWriter> write) => Bridge.Ask(writer =>
    {
        writer.WriteStartObject();
        writer.WriteStartObject("translation");
        writer.WriteString("call", call);
        write(writer);
        writer.WriteEndObject();
        writer.WriteEndObject();
    });

    private static void Write(Utf8JsonWriter writer, string name, object? value)
    {
        switch (value)
        {
            case bool flag: writer.WriteBoolean(name, flag); break;
            case double number: writer.WriteNumber(name, number); break;
            case string text: writer.WriteString(name, text); break;
            default: writer.WriteNull(name); break;
        }
    }
}
