using System.Globalization;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Wording;

/// <summary>The languages of the app, by the names that they have in <c>spec/strings</c>.</summary>
public static class Languages
{
    public const string TraditionalChinese = "zh-Hant";
    public const string SimplifiedChinese = "zh-Hans";
    public const string English = "en";
    public const string Japanese = "ja";

    public static IReadOnlyList<string> All { get; } = [TraditionalChinese, SimplifiedChinese, English, Japanese];

    /// <summary>The one that suits this language of Windows, such as <c>zh-TW</c>, whatever the region. Null for all others.</summary>
    public static string? Match(string name)
    {
        var parts = name.ToLowerInvariant().Split('-');
        return parts[0] switch
        {
            "zh" => parts[1..].Any(part => part is "hant" or "tw" or "hk" or "mo") ? TraditionalChinese : SimplifiedChinese,
            "en" => English,
            "ja" => Japanese,
            _ => null,
        };
    }

    /// <param name="preferred">The languages that the user prefers in Windows, the best one first.</param>
    public static string Choose(Language chosen, IEnumerable<string> preferred) => chosen == Language.System
        ? preferred.Select(Match).FirstOrDefault(match => match is not null) ?? English
        : Choices.Languages.Of(chosen);

    /// <summary>For dates.</summary>
    public static CultureInfo Culture(string language) => CultureInfo.GetCultureInfo(language switch
    {
        TraditionalChinese => "zh-TW",
        SimplifiedChinese => "zh-CN",
        Japanese => "ja-JP",
        _ => "en-US",
    });
}
