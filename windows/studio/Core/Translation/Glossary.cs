using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <param name="Translation">Null keeps the word as it is.</param>
public sealed record GlossaryEntry(string Word, string? Translation);

/// <summary>
/// Words that the user wants to have translated in a certain way, or not at all. In the settings they are JSON in a text. How long they can
/// be and how many of them there can be is up to the core.
/// </summary>
public sealed class Glossary
{
    private readonly string _text;

    private Glossary(string text)
    {
        _text = text;
        Entries = ModelJson.ReadText<IReadOnlyList<GlossaryEntry>>(text, entries =>
        [
            .. entries.EnumerateArray()
                .Select(entry => new GlossaryEntry(ModelJson.Word(entry, "word"), ModelJson.Part(entry, "translation")?.GetString())),
        ]) ?? [];
    }

    /// <summary>In the order in which they were added.</summary>
    public IReadOnlyList<GlossaryEntry> Entries { get; }

    public static Glossary Of(PreferenceModel preferences) => new(preferences.Get(TranslationKey.Glossary));

    /// <summary>Adds a word, or changes what was said about it.</summary>
    /// <param name="translation">Without one the word stays as it is.</param>
    /// <returns>False when there is no room for it, or nothing to add.</returns>
    public static bool Put(PreferenceModel preferences, string word, string translation)
    {
        var answer = TranslationGuide.Ask("glossary-with", writer =>
        {
            writer.WriteString("text", Of(preferences)._text);
            writer.WriteString("word", word);
            writer.WriteString("translation", string.IsNullOrWhiteSpace(translation) ? null : translation);
        });
        if (!answer.GetProperty("isChanged").GetBoolean()) return false;
        preferences.Set(TranslationKey.Glossary, ModelJson.Word(answer, "text"));
        return true;
    }

    public static void Remove(PreferenceModel preferences, string word)
    {
        var answer = TranslationGuide.Ask("glossary-without", writer =>
        {
            writer.WriteString("text", Of(preferences)._text);
            writer.WriteString("word", word);
        });
        preferences.Set(TranslationKey.Glossary, ModelJson.Word(answer, "text"));
    }
}
