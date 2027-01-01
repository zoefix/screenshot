using System.Text.RegularExpressions;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed partial class SearchTests
{
    private static IReadOnlyList<Entry> Find(string query, string language = Languages.TraditionalChinese)
    {
        var texts = Texts.Load(language);
        return Search.Find(query, key => texts.GetValueOrDefault(key, key));
    }

    private static IEnumerable<string> Names(string query, string language = Languages.TraditionalChinese) =>
        Find(query, language).Select(entry => entry.Name);

    [Fact]
    public void Everything_that_the_user_can_change_can_be_found()
    {
        var found = Catalogue.All.SelectMany(entry => entry.Settings).ToHashSet();
        // These are remembered where they are used: the tools of the editor, the picture of the camera, the pen during a recording, and how
        // a translation is shown.
        Setting[] remembered = [Key.EditorMarkStyles, Key.CameraSize, Key.CameraCorner, Key.DrawingFades, TranslationKey.View];
        Assert.All(Key.All.Except(remembered), setting => Assert.Contains(setting, found));
        Assert.All(remembered, setting => Assert.DoesNotContain(setting, found));
    }

    [Theory]
    [InlineData("")]
    [InlineData("  ")]
    [InlineData("qqqq")]
    public void Finds_nothing_for_nothing_and_for_nonsense(string query) => Assert.Empty(Find(query));

    [Theory]
    [InlineData("陰影", "studio.style.shadow")]
    [InlineData("浮水印", "studio.style.watermark")]
    [InlineData("檔名", "studio.capture.name")]
    [InlineData("登入", "studio.general.login")]
    [InlineData("PrtScn", "studio.shortcuts.replace")]
    [InlineData("剪取工具", "studio.shortcuts.replace")]
    [InlineData("AVIF", "studio.style.format")]
    [InlineData("oklch", "studio.capture.color")]
    [InlineData("16:9", "studio.style.ratio")]
    [InlineData("授權", "studio.about.license")]
    [InlineData("擷取文字", "studio.shortcut.text")]
    [InlineData("保留截圖", "history.pane.keep")]
    [InlineData("永遠", "history.pane.days")]
    [InlineData("網路銀行", "history.pane.excluded")]
    [InlineData("全部刪除", "history.pane.used")]
    [InlineData("刪除前", "history.pane.asks")]
    [InlineData("錄影 倒數", "record.countdown")]
    [InlineData("麥克風", "record.microphone")]
    [InlineData("鏡像", "record.camera")]
    [InlineData("HEVC", "movie.format")]
    [InlineData("回溯", "replay")]
    [InlineData("翻譯成", "translation.target")]
    [InlineData("簡繁", "translation.engine")]
    [InlineData("ollama", "translation.engine")]
    [InlineData("Claude", "translation.service")]
    [InlineData("API", "translation.key")]
    [InlineData("中斷連線", "translation.key")]
    [InlineData("推理強度", "translation.effort")]
    [InlineData("溫度", "translation.advanced")]
    [InlineData("proxy", "translation.advanced")]
    [InlineData("Codex", "translation.engine")]
    [InlineData("專有名詞", "translation.glossary")]
    [InlineData("不再允許", "studio.privacy.models")]
    public void Finds_what_people_look_for(string query, string name) => Assert.Equal(name, Names(query).First());

    [Fact]
    public void Names_come_before_everything_around_them()
    {
        var found = Names("shadow", Languages.English).ToList();
        Assert.Equal("studio.style.shadow", found[0]);
        Assert.Contains("studio.style.padding", found);
    }

    [Fact]
    public void All_words_have_to_match()
    {
        Assert.NotEmpty(Find("縮圖 位置"));
        Assert.Empty(Find("圓角 檔名"));
    }

    [Fact]
    public void Does_not_mind_how_letters_are_written()
    {
        Assert.Contains("studio.style.format", Names("ａｖｉｆ"));
        Assert.Contains("studio.capture.pointer", Names("POINTER", Languages.English));
    }

    [Fact]
    public void Whoever_looks_for_a_page_finds_everything_on_it()
    {
        var texts = Texts.Load(Languages.English);
        foreach (var pane in Enum.GetValues<Pane>())
        {
            var found = Find(texts[Search.Title(pane)], Languages.English);
            Assert.All(Catalogue.All.Where(entry => entry.Pane == pane), entry => Assert.Contains(entry, found));
        }
    }

    /// <summary>What belongs to a model has no place where nobody asks one.</summary>
    [Fact]
    public void Whatever_needs_somebody_who_translates_says_so()
    {
        var always = Catalogue.All.Where(entry => entry is { Pane: Pane.Translation, Engines: null }).Select(entry => entry.Name);
        Check.Same(["translation.target", "translation.second", "translation.engine", "translation.glossary"], always);
        Assert.DoesNotContain(Catalogue.All, entry => entry.Engines?.Contains(TranslationEngine.System) == true);
    }

    /// <summary>More would be too much to take in. The last three about style are in a group that is closed at first.</summary>
    [Theory]
    [InlineData(OutputStyle.Transparent)]
    [InlineData(OutputStyle.Backdrop)]
    [InlineData(OutputStyle.Plain)]
    public void No_page_has_too_much_on_it(OutputStyle style)
    {
        var shown = Catalogue.All.Where(entry => entry.Styles is null || entry.Styles.Contains(style));
        foreach (var page in shown.GroupBy(entry => entry.Pane))
        {
            Assert.InRange(page.Count() - (page.Key == Pane.Style ? 3 : 0), 1, 12);
        }
    }

    /// <summary>While an area is being selected, the other program shows the same list (windows/screenshot/src/overlay/hints.rs).</summary>
    [Fact]
    public void The_keys_are_those_that_really_work()
    {
        var hints = Repository.Read("windows/screenshot/src/overlay/hints.rs");
        var names = Constants().Matches(Repository.Read("windows/screenshot/build/texts.rs"))
            .ToDictionary(match => match.Groups[1].Value, match => match.Groups[2].Value);
        Check.Same(Rows("ALL_BEFORE"), SelectionKeys.Before.Select(Described));
        Check.Same(Rows("ALL_AFTER"), SelectionKeys.After.Select(Described));

        static string Described(SelectionKey key) => $"{string.Join('+', key.Caps)} {key.Meaning}";

        IEnumerable<string> Rows(string list)
        {
            var start = hints.IndexOf($"const {list}:", StringComparison.Ordinal);
            return Lines().Matches(hints[start..hints.IndexOf("];", start, StringComparison.Ordinal)]).Select(row =>
            {
                var caps = Caps().Matches(row.Groups[1].Value)
                    .Select(cap => cap.Groups[1].Success ? cap.Groups[1].Value : names[cap.Groups[2].Value]);
                return $"{string.Join('+', caps)} {names[row.Groups[2].Value]}";
            });
        }
    }

    [GeneratedRegex("\\(\"(\\w+)\", \"([\\w.]+)\"\\)")]
    private static partial Regex Constants();

    [GeneratedRegex(@"\(&\[(.+?)\], texts::(\w+)\)")]
    private static partial Regex Lines();

    [GeneratedRegex("Cap::(?:Name\\(\"(.+?)\"\\)|Word\\(texts::(\\w+)\\))")]
    private static partial Regex Caps();
}
