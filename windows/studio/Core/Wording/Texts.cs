using System.Text.Json;

namespace Screenshot.Studio.Wording;

/// <summary>The texts of the app, which come from <c>spec/strings</c>. The build has put them into one resource.</summary>
public static class Texts
{
    private static Dictionary<string, string> s_texts = [];

    /// <summary>Whatever shows a text has to show it anew.</summary>
    public static event Action? Changed;

    /// <summary>One of <see cref="Languages.All"/>.</summary>
    public static string Language { get; private set; } = "";

    public static void Use(string language)
    {
        if (language == Language) return;
        s_texts = Load(language);
        Language = language;
        Changed?.Invoke();
    }

    public static string? Find(string key) => s_texts.GetValueOrDefault(key);

    /// <summary>The key itself where there is no text, which the tests prevent.</summary>
    public static string Of(string key) => Find(key) ?? key;

    public static string Of(string key, params ReadOnlySpan<object> values) => Filling.Fill(Of(key), values);

    /// <summary>All texts in this language, by their keys.</summary>
    public static Dictionary<string, string> Load(string language)
    {
        using var stream = typeof(Texts).Assembly.GetManifestResourceStream("texts.json")
            ?? throw new InvalidOperationException("The program has no texts.");
        var json = new byte[stream.Length];
        stream.ReadExactly(json);
        var texts = new Dictionary<string, string>(1024);
        var reader = new Utf8JsonReader(json);
        reader.Read();
        while (reader.Read() && reader.TokenType == JsonTokenType.PropertyName)
        {
            var isWanted = reader.ValueTextEquals(language);
            reader.Read();
            if (!isWanted)
            {
                reader.Skip();
                continue;
            }
            while (reader.Read() && reader.TokenType == JsonTokenType.PropertyName)
            {
                var key = reader.GetString()!;
                reader.Read();
                texts[key] = reader.GetString()!;
            }
        }
        return texts;
    }
}
