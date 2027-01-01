using System.Globalization;
using System.Text.RegularExpressions;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Both programs have a list of all settings, and there is no way to share one. So this one is compared with the other.</summary>
public sealed partial class SettingTests
{
    private static readonly string s_source = Repository.Read("windows/settings/src/keys.rs");

    /// <summary>Those that there are once for each service, or for each assistant.</summary>
    private static readonly IReadOnlyList<Agreed> s_families =
    [
        .. Families().Matches(s_source).Select(match => match.Groups).SelectMany(part => Listed(part["of"].Value).Select(one =>
            new Agreed($"{part["prefix"].Value}.{one}.{part["field"].Value}", true, part["type"].Value, part["rest"].Value))),
    ];

    private static readonly IReadOnlyList<Agreed> s_agreed =
    [
        .. Settings().Matches(s_source)
            .Select(match => match.Groups)
            .Select(part => new Agreed(part["name"].Value, part["who"].Value == "user", part["type"].Value, part["rest"].Value)),
        .. s_families,
    ];

    private static readonly Dictionary<string, List<(string Case, string Text)>> s_choices =
        Lists().Matches(Repository.Read("windows/settings/src/choices.rs")).ToDictionary(
            list => list.Groups["name"].Value,
            list => Cases().Matches(list.Groups["cases"].Value)
                .Select(one => (one.Groups["case"].Value, one.Groups["text"].Value)).ToList());

    [Fact]
    public void Everything_that_the_user_can_change_is_here_and_nothing_else()
    {
        Assert.True(s_agreed.Count - s_families.Count > 35, "the list of the other program looks different now");
        var families = s_families.Select(one => one.Name).ToHashSet();
        Check.Same(
            s_agreed.Where(one => one.IsPublic && !families.Contains(one.Name)).Select(one => one.Name),
            Key.All.Where(setting => setting.IsPublic && !families.Contains(setting.Name)).Select(setting => setting.Name));
        Assert.All(Key.All, setting => Assert.Contains(s_agreed, one => one.Name == setting.Name && one.IsPublic == setting.IsPublic));
    }

    [Fact]
    public void Every_service_and_every_assistant_has_settings_of_its_own()
    {
        Check.Same(Listed("SERVICES"), TranslationKey.Services);
        Check.Same(Listed("ASSISTANTS"), TranslationKey.Assistants);
        var all = TranslationKey.Services.SelectMany(service => TranslationKey.OfService(service).All)
            .Concat(TranslationKey.Assistants.SelectMany(assistant => TranslationKey.OfAssistant(assistant).All));
        Check.Same(
            s_families.Select(one => one.Name).Order(StringComparer.Ordinal),
            all.Select(setting => setting.Name).Order(StringComparer.Ordinal));
        Assert.Equal("translate.openai.model", TranslationKey.OfService("openai").Model.Name);
        Assert.Equal("translate.assistant.codex.effort", TranslationKey.OfAssistant("codex").Effort.Name);
    }

    [Fact]
    public void Both_begin_with_the_same_values() =>
        Assert.All(Key.All, setting => Assert.Equal(Standard(s_agreed.First(one => one.Name == setting.Name)), setting.RawStandard));

    [Fact]
    public void Both_have_the_same_limits()
    {
        var limits = s_agreed.Select(one => (one.Name, Limits: Clamps().Match(one.Rest))).Where(one => one.Limits.Success).ToList();
        // The temperature and the longest answer, once for each service.
        Assert.Equal(8 + 2 * TranslationKey.Services.Count, limits.Count);
        foreach (var (name, match) in limits)
        {
            var setting = Key.All.First(one => one.Name == name);
            Assert.Equal(Number(match.Groups["least"].Value), setting.Tidy(-1e9));
            Assert.Equal(Number(match.Groups["most"].Value), setting.Tidy(1e9));
        }
    }

    [Fact]
    public void Both_have_the_same_choices_in_the_same_order()
    {
        Compare("Language", Choices.Languages);
        Compare("OutputStyle", Choices.Styles);
        Compare("ShadowChoice", Choices.Shadows);
        Compare("BackdropChoice", Choices.Backdrops);
        Compare("OutputRatio", Choices.Ratios);
        Compare("ImageFormat", Choices.Formats);
        Compare("ImageScale", Choices.Scales);
        Compare("ColorFormat", Choices.Colors);
        Compare("TranslationEngine", Choices.Engines);
        Compare("TranslationView", Choices.TranslationViews);
        Compare("ThumbnailSide", Choices.Sides);
        Compare("RecordFormat", Choices.RecordFormats);
        Compare("CameraShape", Choices.CameraShapes);
        Compare("CameraCorner", Choices.CameraCorners);
        Compare("ShownKeys", Choices.ShownKeys);
        Assert.Equal(15, s_choices.Count);

        static void Compare<T>(string name, Names<T> names)
            where T : struct, Enum
        {
            Check.Same(s_choices[name].Select(one => one.Text), names.All.Select(names.Of));
            Check.Same(s_choices[name].Select(one => one.Case), names.All.Select(choice => choice.ToString()));
        }
    }

    [Fact]
    public void Nonsense_counts_as_what_the_app_came_with()
    {
        Assert.Equal(OutputStyle.Transparent, Key.Style.Read("sepia"));
        Assert.Equal(16, Key.CornerRadius.Read("large"));
        Assert.Equal(6, Key.ThumbnailSeconds.Read(null));
        Assert.Equal("[]", Key.Presets.Read(true));
        Assert.True(Key.ShowThumbnail.Read("yes"));
        // A hot key that would swallow normal typing is none.
        Assert.Null(Key.CaptureKey.Read("shift+65"));
        Assert.Equal("openai", TranslationKey.CloudService.Read("nobody"));
        Assert.Null(TranslationKey.OfService("openai").Temperature.Read("warm"));
        foreach (var setting in Key.All)
        {
            foreach (var nonsense in new object?[] { null, true, 5.5, "nonsense" })
            {
                var tidied = setting.Tidy(nonsense);
                Assert.Equal(tidied, setting.Tidy(tidied));
            }
        }
    }

    [Theory]
    [InlineData(0, 15)]
    [InlineData(22, 15)]
    [InlineData(23, 30)]
    [InlineData(45, 30)]
    [InlineData(46, 60)]
    [InlineData(600, 60)]
    public void The_last_seconds_have_three_lengths(double wanted, int kept) => Assert.Equal(kept, Key.ReplaySeconds.Read(wanted));

    // Formats

    [Fact]
    public void All_formats_are_on_offer_until_somebody_knows_better()
    {
        Check.Same(Choices.Formats.All, Choices.Offered(null, ImageFormat.Png));
        Check.Same(Choices.Formats.All, Choices.Offered([], ImageFormat.Png));
    }

    [Fact]
    public void A_format_that_this_computer_cannot_write_is_only_there_while_it_is_chosen()
    {
        ImageFormat[] writable = [ImageFormat.Png, ImageFormat.Jpeg, ImageFormat.Webp];
        Check.Same(writable, Choices.Offered(writable, ImageFormat.Jpeg));
        Check.Same([ImageFormat.Png, ImageFormat.Jpeg, ImageFormat.Avif, ImageFormat.Webp], Choices.Offered(writable, ImageFormat.Avif));
        Assert.False(ImageFormat.Avif.IsWritable(writable));
        Assert.True(ImageFormat.Avif.IsWritable(null));
    }

    private static object? Standard(Agreed setting)
    {
        var text = setting.Rest.Split(", |")[0];
        if (text.StartsWith("Some(HotKey::new(CONTROL_SHIFT, 0x", StringComparison.Ordinal))
        {
            var digits = text.Split("0x")[1].Split(')')[0];
            return new HotKey(Modifiers.Control | Modifiers.Shift, Convert.ToUInt16(digits, 16)).ToString();
        }
        if (text.StartsWith("None", StringComparison.Ordinal)) return null;
        if (text.StartsWith("String::new()", StringComparison.Ordinal)) return "";
        if (text.StartsWith('"')) return text[1..text.IndexOf('"', 1)];
        if (text is "true" or "false") return text == "true";
        if (s_choices.TryGetValue(setting.Type, out var choices)) return choices.First(one => text == $"{setting.Type}::{one.Case}").Text;
        return Number(text);
    }

    private static double Number(string text) => double.Parse(text.Replace("_", ""), CultureInfo.InvariantCulture);

    /// <summary>A list of names, such as <c>const SERVICES: &amp;[&amp;str] = &amp;["openai", …];</c>.</summary>
    private static IReadOnlyList<string> Listed(string name)
    {
        var start = s_source.IndexOf($"const {name}: ", StringComparison.Ordinal);
        var list = s_source[start..s_source.IndexOf("];", start, StringComparison.Ordinal)];
        return [.. Quoted().Matches(list).Select(one => one.Groups[1].Value)];
    }

    /// <summary>What may become of other values can go on in the next line.</summary>
    [GeneratedRegex("""^    (?<who>user|own) \w+: (?<type>[^=]+?) = "(?<name>[^"]+)", (?<rest>.+)[;{]$""", RegexOptions.Multiline)]
    private static partial Regex Settings();

    /// <summary>The same for those that there are once for each service.</summary>
    [GeneratedRegex(
        """^        \w+\((?<of>\w+), "(?<prefix>[^"]+)"\): (?<type>[^=]+?) = "(?<field>[^"]+)", (?<rest>[^;]+);$""",
        RegexOptions.Multiline)]
    private static partial Regex Families();

    [GeneratedRegex("\"(\\w+)\"")]
    private static partial Regex Quoted();

    [GeneratedRegex(@"\.clamp\((?<least>[\d._]+), (?<most>[\d._]+)\)")]
    private static partial Regex Clamps();

    [GeneratedRegex("""^    (?<name>\w+) \{(?<cases>[^}]*"[^}]*)\}""", RegexOptions.Multiline)]
    private static partial Regex Lists();

    [GeneratedRegex("""(?<case>\w+) = "(?<text>[^"]+)"[,\s]*""")]
    private static partial Regex Cases();

    /// <param name="Rest">What it begins with, and perhaps what may become of other values.</param>
    private sealed record Agreed(string Name, bool IsPublic, string Type, string Rest);
}
