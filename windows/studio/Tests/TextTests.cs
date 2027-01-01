using System.Text.Json;
using System.Text.RegularExpressions;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class FillingTests
{
    /// <summary>With the same examples as the tests of the app for macOS (LocalizationTests.swift).</summary>
    [Theory]
    [InlineData("文字會送到 %@，費用由你支付", "api.example.com", "文字會送到 api.example.com，費用由你支付")]
    [InlineData("文字會送到 %@，費用由你支付", "上面的網址", "文字會送到上面的網址，費用由你支付")]
    [InlineData("%@ 不接受這把金鑰", "其他相容服務", "其他相容服務不接受這把金鑰")]
    [InlineData("還沒有 %@ 的金鑰", "Kimi", "還沒有 Kimi 的金鑰")]
    [InlineData("還沒有 %@ 的金鑰", "其他 服務", "還沒有其他 服務的金鑰")]
    [InlineData("Text goes to %@ now", "上面的網址", "Text goes to 上面的網址 now")]
    [InlineData("%@に送信", "上記のアドレス", "上記のアドレスに送信")]
    [InlineData("在 %@ 中", "", "在  中")]
    public void A_Chinese_word_needs_no_space_beside_it(string text, string word, string result) =>
        Assert.Equal(result, Filling.Fill(text, word));

    [Fact]
    public void Numbers_keep_theirs() => Assert.Equal("其他相容服務再 5 秒後繼續", Filling.Fill("%@ 再 %d 秒後繼續", "其他相容服務", 5));

    [Fact]
    public void Values_have_their_place()
    {
        Assert.Equal("42%", Filling.Fill("%d%%", 42));
        Assert.Equal("“Shadow” first “Clear”", Filling.Fill("“%2$@” first “%1$@”", "Clear", "Shadow"));
        Assert.Equal("a  b", Filling.Fill("a %@ b"));
        Assert.Equal("100% of it", Filling.Fill("100% of it", "x"));
        // What somebody else has written is no text to fill in.
        Assert.Equal("%@ and %d", Filling.Fill("%@", "%@ and %d"));
    }
}

public sealed class LanguagesTests
{
    [Theory]
    [InlineData("zh-TW", Languages.TraditionalChinese)]
    [InlineData("zh-Hant-HK", Languages.TraditionalChinese)]
    [InlineData("zh-HK", Languages.TraditionalChinese)]
    [InlineData("zh-CN", Languages.SimplifiedChinese)]
    [InlineData("zh-Hans-SG", Languages.SimplifiedChinese)]
    [InlineData("zh", Languages.SimplifiedChinese)]
    [InlineData("en-GB", Languages.English)]
    [InlineData("ja-JP", Languages.Japanese)]
    [InlineData("fr-FR", null)]
    [InlineData("", null)]
    public void Knows_the_names_of_Windows(string name, string? language) => Assert.Equal(language, Languages.Match(name));

    [Fact]
    public void Takes_the_first_one_that_it_speaks()
    {
        Assert.Equal(Languages.Japanese, Languages.Choose(Language.System, ["fr-FR", "ja-JP", "en-US"]));
        Assert.Equal(Languages.English, Languages.Choose(Language.System, ["fr-FR"]));
        Assert.Equal(Languages.English, Languages.Choose(Language.System, []));
        Assert.Equal(Languages.SimplifiedChinese, Languages.Choose(Language.SimplifiedChinese, ["ja-JP"]));
    }

    [Fact]
    public void Every_choice_leads_to_a_language_that_there_is() =>
        Assert.All(Choices.Languages.All, choice => Assert.Contains(Languages.Choose(choice, []), Languages.All));
}

public sealed class MomentsTests
{
    private static readonly DateTimeOffset s_moment = new(new DateTime(2026, 12, 31, 14, 5, 0, DateTimeKind.Local));

    [Theory]
    [InlineData(Languages.TraditionalChinese, "2026年12月31日", "2026年12月31日 14:05")]
    [InlineData(Languages.SimplifiedChinese, "2026年12月31日", "2026年12月31日 14:05")]
    [InlineData(Languages.Japanese, "2026年12月31日", "2026年12月31日 14:05")]
    [InlineData(Languages.English, "December 31, 2026", "December 31, 2026, 2:05 PM")]
    public void Are_written_as_people_write_them(string language, string day, string time)
    {
        Assert.Equal(day, Moments.Day(s_moment, language));
        // Some versions of the tables that Windows has put a narrow space before the last part.
        Assert.Equal(time, Moments.Time(s_moment, language).Replace('\u202F', ' '));
    }

    [Fact]
    public void Sizes_have_one_digit_after_the_point()
    {
        Assert.Equal("58.2 MB", Moments.Megabytes(61_000_000));
        Assert.Equal("0.1 MB", Moments.Megabytes(1));
    }

    [Theory]
    [InlineData(0, "0 KB")]
    [InlineData(1, "1 KB")]
    [InlineData(1_000, "1 KB")]
    [InlineData(999_000, "999 KB")]
    [InlineData(1_000_000, "1 MB")]
    [InlineData(61_260_000, "61.3 MB")]
    [InlineData(2_000_000_000, "2 GB")]
    [InlineData(12_345_678_900, "12.35 GB")]
    public void The_history_counts_like_its_limit(long bytes, string size) => Assert.Equal(size, Moments.Size(bytes));
}

/// <summary>The build has put all texts into one resource, and these tests read what the program reads.</summary>
public sealed partial class TextTests
{
    private static readonly Dictionary<string, Dictionary<string, string>> s_texts =
        Languages.All.ToDictionary(language => language, Texts.Load);

    [Fact]
    public void All_languages_say_the_same_things()
    {
        var keys = s_texts[Languages.TraditionalChinese].Keys.Order(StringComparer.Ordinal).ToList();
        Assert.True(keys.Count > 500);
        Assert.All(Languages.All, language => Check.Same(keys, s_texts[language].Keys.Order(StringComparer.Ordinal)));
        Assert.All(s_texts.Values.SelectMany(texts => texts), text => Assert.False(string.IsNullOrWhiteSpace(text.Value), text.Key));
    }

    [Fact]
    public void All_languages_have_the_same_places_for_values()
    {
        foreach (var (key, text) in s_texts[Languages.TraditionalChinese])
        {
            Assert.All(Languages.All, language => Check.Same(Values(text), Values(s_texts[language][key])));
        }

        static IEnumerable<string> Values(string text) =>
            Placeholders().Matches(text).Select(match => match.Value).Order(StringComparer.Ordinal);
    }

    [Fact]
    public void Windows_has_the_last_word()
    {
        using var shared = JsonDocument.Parse(Repository.Read("spec/strings/studio.json"));
        using var own = JsonDocument.Parse(Repository.Read("spec/strings/windows/studio.json"));
        var isDifferent = false;
        foreach (var text in own.RootElement.EnumerateObject())
        {
            Assert.Equal(text.Value.GetProperty("zh-Hant").GetString(), s_texts[Languages.TraditionalChinese][text.Name]);
            isDifferent |= shared.RootElement.TryGetProperty(text.Name, out _);
        }
        Assert.True(isDifferent);
    }

    /// <summary>In the languages that are written for Windows by hand.</summary>
    [Theory]
    [InlineData(Languages.TraditionalChinese)]
    [InlineData(Languages.English)]
    public void Nothing_in_the_windows_is_about_a_Mac(string language) => Assert.All(
        Used().Where(key => !key.StartsWith("update.failed.", StringComparison.Ordinal)),
        key => Assert.DoesNotMatch("Mac|Finder|選單列|menu bar|⌘|⌥|⌃|Return", s_texts[language][key]));

    /// <summary>Windows writes some words in another way than macOS, or has other ones.</summary>
    [Theory]
    [InlineData(Languages.TraditionalChinese, "通知區(?!域)")]
    [InlineData(Languages.SimplifiedChinese, "点按")]
    [InlineData(Languages.Japanese, "ウインドウ|サムネール|パソコン|ログイン|(ポインタ|フォルダ|エディタ|ブラウザ|コンピュータ|プロセッサ)(?!ー)")]
    public void The_words_are_those_of_Windows(string language, string others) =>
        Assert.All(Used(), key => Assert.DoesNotMatch(others, s_texts[language][key]));

    [Fact]
    public void Every_text_that_the_program_asks_for_exists() =>
        Assert.All(Used(), key => Assert.True(s_texts[Languages.English].ContainsKey(key), $"there is no text {key}"));

    [Fact]
    public void Every_text_for_the_windows_is_needed()
    {
        using var own = JsonDocument.Parse(Repository.Read("spec/strings/windows/studio.json"));
        var used = Used().ToHashSet();
        Assert.All(own.RootElement.EnumerateObject(), text => Assert.True(used.Contains(text.Name), $"nobody needs {text.Name}"));
    }

    /// <summary>The keys in the sources, with those that are put together from a name and a choice.</summary>
    private static IEnumerable<string> Used()
    {
        var known = s_texts[Languages.English].Keys;
        var sources = new[] { "App", "Core" }.Select(folder => Path.Combine(Repository.Folder, "windows", "studio", folder))
            .SelectMany(folder => Directory.EnumerateFiles(folder, "*.cs", SearchOption.AllDirectories))
            .Where(file => !file.Split(Path.DirectorySeparatorChar).Any(part => part is "obj" or "bin"))
            .Select(File.ReadAllText);
        var settings = Key.All.Select(setting => setting.Name).ToHashSet();
        foreach (var key in sources.SelectMany(source => Keys().Matches(source)).Select(match => match.Groups[1].Value).Distinct())
        {
            if (settings.Contains(key)) continue;
            if (!key.Contains('{'))
            {
                yield return key;
                continue;
            }
            // Something in braces stands for a single part, and there has to be a text for at least one value.
            var pattern = $"^{Braces().Replace(Regex.Escape(key), "[^.]+")}$";
            var found = known.Where(one => Regex.IsMatch(one, pattern)).ToList();
            Assert.True(found.Count > 0, $"there is no text like {key}");
            foreach (var one in found) yield return one;
        }
        foreach (var entry in Catalogue.All.SelectMany(entry => entry.Texts.Prepend(entry.Name))) yield return entry;
    }

    [GeneratedRegex("""%(?:[1-9]\$)?[@d]""")]
    private static partial Regex Placeholders();

    /// <summary>Whatever looks like a key. Names of settings do so as well, and those of files that are left out here.</summary>
    [GeneratedRegex(
        "\"((?:studio|action|history|editor|marks|amount|secrets|read|thumbnail|selection|open|access|menu|hint|key|file|error|backdrop"
        + "|movie|record|replay|translation|translate)\\.(?!json\")[A-Za-z0-9.\\-{}():_ ]+)\"")]
    private static partial Regex Keys();

    /// <summary>What <see cref="Regex.Escape"/> has made of them.</summary>
    [GeneratedRegex(@"\\\{.*?\}")]
    private static partial Regex Braces();
}
