using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Translation;

/// <summary>
/// Into which languages something is translated as long as the user has not chosen any. The program that translates comes to the same
/// answers (windows/translation/src/languages.rs).
/// </summary>
/// <param name="offered">Those to choose from.</param>
public sealed class TranslationLanguages(PreferenceModel preferences, IReadOnlyList<LanguageFacts> offered)
{
    /// <summary>What the user wants to read: what they have chosen, or the language of the app.</summary>
    /// <param name="app">One of <see cref="Languages.All"/>.</param>
    public LanguageFacts Target(string app) =>
        Find(preferences.Get(TranslationKey.Target)) ?? Find(app) ?? Find(Languages.English) ?? offered[0];

    /// <summary>For text that is in that language already. English, unless that is the first one.</summary>
    /// <param name="preferred">The languages that the user prefers in Windows, the best one first.</param>
    public LanguageFacts Second(string app, IEnumerable<string> preferred)
    {
        var target = Target(app);
        string[] wishes = [preferences.Get(TranslationKey.Second), Languages.English, .. preferred, Languages.Japanese];
        return wishes.Select(Find).OfType<LanguageFacts>().FirstOrDefault(language => !IsSame(language.Tag, target.Tag)) ?? target;
    }

    /// <summary>All but the first one, because text in that is what the second one is for.</summary>
    public IReadOnlyList<LanguageFacts> BesidesTarget(string app)
    {
        var target = Target(app);
        return [.. offered.Where(language => !IsSame(language.Tag, target.Tag))];
    }

    /// <summary>The very same one on the list, or one that only belongs to another region.</summary>
    private LanguageFacts? Find(string tag) => tag.Length == 0
        ? null
        : offered.FirstOrDefault(language => language.Tag == tag) ?? offered.FirstOrDefault(language => IsSame(language.Tag, tag));

    /// <summary>Whatever the region. Only Chinese is written in two ways, and that makes a difference.</summary>
    private static bool IsSame(string one, string other) => Main(one) == Main(other);

    private static string Main(string tag) => Languages.Match(tag) ?? tag.Split('-')[0].ToLowerInvariant();
}
