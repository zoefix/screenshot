using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>What the core says about everybody who translates.</summary>
public sealed class TranslationGuideTests
{
    private readonly PreferenceModel _preferences = new Bench().Preferences;
    private readonly TranslationGuide _guide = new("TW");

    private TranslationFacts Facts => _guide.Facts;

    [Fact]
    public void Everybody_has_settings()
    {
        Check.Same(TranslationKey.Services.Order(), Facts.Services.Select(service => service.Id).Order());
        Check.Same(TranslationKey.Assistants, Facts.Assistants.Select(assistant => assistant.Id));
        Assert.All(new[] { true, false }, isLocal => Assert.NotEmpty(Facts.ServicesAt(isLocal)));
        // Only one of them has no name of its own, because nobody knows its address but the user.
        var custom = Assert.Single(Facts.Services, service => service.Name is null);
        Assert.Equal(("custom", false, ""), (custom.Id, custom.NeedsKey, custom.Site(null).Endpoint("chat")));
    }

    [Fact]
    public void There_is_a_text_for_everything_that_it_says()
    {
        var texts = Texts.Load(Languages.English);
        foreach (var site in Facts.Services.SelectMany(service => service.Sites))
        {
            Assert.Contains($"translation.region.{site.Region}", texts);
            Assert.All(site.Protocols, one => Assert.NotEqual(one.Protocol, TranslationWords.Protocol(one.Protocol)));
        }
        Assert.All(ModelWish.All, wish => Assert.Contains($"translation.wish.{wish}", texts));
    }

    /// <summary>A service that is chosen here may be gone in another version.</summary>
    [Fact]
    public void There_is_always_a_service_of_the_right_kind()
    {
        Assert.Equal("kimi", Facts.Service("kimi", isLocal: false).Id);
        Assert.False(Facts.Service("ollama", isLocal: false).IsLocal);
        Assert.True(Facts.Service("openai", isLocal: true).IsLocal);
    }

    [Fact]
    public void People_get_their_key_where_they_are()
    {
        var kimi = Facts.Service("kimi", isLocal: false);
        Assert.Equal("world", kimi.UsualRegion);
        Assert.Equal("china", new TranslationGuide("CN").Facts.Service("kimi", isLocal: false).UsualRegion);
        Assert.StartsWith("https://", kimi.Site(null).KeyPage);
        Assert.NotEqual(kimi.Site(null).KeyPage, kimi.Site("china").KeyPage);
        Assert.Equal(kimi.Site(null), kimi.Site("nowhere"));
    }

    [Fact]
    public void The_settings_lead_to_a_service()
    {
        var settings = TranslationKey.OfService("kimi");
        var model = new ModelChoice("moon", "Moon", new ModelTraits(true, ["off", "low"], [ModelWish.Limit]));
        _preferences.Set(settings.Region, "china");
        _preferences.Set(settings.Protocol, "messages");
        _preferences.Set(settings.Model, model.Text);
        _preferences.Set(settings.Effort, "low");
        _preferences.Set(settings.Temperature, 0.25);
        _preferences.Set(settings.Limit, 4_000);
        _preferences.Set(settings.SeesPicture, false);
        _preferences.Set(settings.Extras, """{"a":1}""");
        var way = _guide.Way("kimi", _preferences);
        Assert.Equal(("api.moonshot.cn", false), (way.Host, way.IsOnThisComputer));
        var options = new ModelOptions("low", 0.25, 4_000, false, """{"a":1}""");
        Assert.Equal(new ModelAccess("kimi", "messages", "https://api.moonshot.cn/anthropic", model, options, ""), way.Access);
    }

    [Fact]
    public void A_model_on_this_computer_stays_there()
    {
        var way = _guide.Way("lmstudio", _preferences);
        Assert.Equal((true, "localhost", ModelChoice.None), (way.IsOnThisComputer, way.Host, way.Access.Model));
        _preferences.Set(TranslationKey.OfService("lmstudio").Endpoint, "nonsense");
        Assert.Equal((false, null), (_guide.Way("lmstudio", _preferences).IsOnThisComputer, _guide.Way("lmstudio", _preferences).Host));
    }

    [Theory]
    [InlineData("", ExtrasState.Fine, "")]
    [InlineData("""{ "service_tier": "flex" }""", ExtrasState.Fine, "")]
    [InlineData("{", ExtrasState.Malformed, "")]
    [InlineData("[]", ExtrasState.Malformed, "")]
    [InlineData("""{ "model": "other" }""", ExtrasState.Reserved, "model")]
    public void Looks_at_what_people_type(string text, ExtrasState state, string name) =>
        Assert.Equal(new ExtrasCheck(state, name), TranslationGuide.Check(text));
}

public sealed class TranslationLanguagesTests
{
    private readonly PreferenceModel _preferences = new Bench().Preferences;
    private readonly TranslationLanguages _languages;

    public TranslationLanguagesTests() => _languages = new TranslationLanguages(_preferences, new TranslationGuide("TW").Facts.Languages);

    private string Second(string app, params string[] preferred) => _languages.Second(app, preferred).Tag;

    /// <summary>With the same examples as the program that translates (windows/translation/src/languages.rs).</summary>
    [Fact]
    public void There_is_always_a_language()
    {
        Assert.Equal("繁體中文", _languages.Target(Languages.TraditionalChinese).Name);
        Assert.Equal("en", Second(Languages.TraditionalChinese));
        Assert.Equal("fr", Second(Languages.English, "en-US", "fr-FR"));
        Assert.Equal("zh-Hant", Second(Languages.English, "zh-TW"));
        Assert.Equal("ja", Second(Languages.English));
        Assert.Equal("ja", Second(Languages.English, "tlh"));
        _preferences.Set(TranslationKey.Target, "ja");
        _preferences.Set(TranslationKey.Second, "ja");
        Assert.Equal(("ja", "en"), (_languages.Target(Languages.English).Tag, Second(Languages.English)));
        _preferences.Set(TranslationKey.Target, "nonsense");
        Assert.Equal("en", _languages.Target(Languages.English).Tag);
    }

    [Fact]
    public void The_second_one_is_never_the_first_one()
    {
        _preferences.Set(TranslationKey.Target, "pt-PT");
        Assert.Equal("pt-PT", _languages.Target(Languages.English).Tag);
        Assert.DoesNotContain("pt-BR", Others());
        _preferences.Set(TranslationKey.Target, "zh-Hans");
        // The other way of writing Chinese is another language here.
        Assert.Contains("zh-Hant", Others());

        IEnumerable<string> Others() => _languages.BesidesTarget(Languages.English).Select(language => language.Tag);
    }
}

public sealed class TranslationWordsTests
{
    /// <summary>Nothing may end without a word, in whatever language.</summary>
    [Fact]
    public void Every_problem_has_words()
    {
        var texts = Texts.Load(Languages.TraditionalChinese);
        foreach (var kind in Enum.GetValues<ProblemKind>())
        {
            Assert.Equal(kind, ModelProblem.Names.Find(ModelProblem.Names.Of(kind)));
            foreach (var isLocal in new[] { true, false })
            {
                var said = TranslationWords.Explain(new ModelProblem(kind, Status: 503), "Ollama", isLocal);
                Assert.DoesNotContain("%", said.In(key => texts[key]));
            }
        }
        string Said(ModelProblem problem) => TranslationWords.Explain(problem, "Ollama", isLocal: true).In(key => texts[key]);
        Assert.Contains("503", Said(new ModelProblem(ProblemKind.Other, Status: 503)));
        Assert.DoesNotContain("0", Said(new ModelProblem(ProblemKind.Other)));
        Assert.StartsWith("Ollama", Said(new ModelProblem(ProblemKind.Unreachable)));
    }

    [Theory]
    [InlineData(Languages.TraditionalChinese, "圖片", "圖片和溫度", "圖片、溫度和上限")]
    [InlineData(Languages.Japanese, "圖片", "圖片、溫度", "圖片、溫度、上限")]
    [InlineData(Languages.English, "圖片", "圖片 and 溫度", "圖片, 溫度, and 上限")]
    public void Several_things_make_one_sentence(string language, string one, string two, string three)
    {
        Assert.Equal("", Listing.Join([], language));
        Assert.Equal(one, Listing.Join(["圖片"], language));
        Assert.Equal(two, Listing.Join(["圖片", "溫度"], language));
        Assert.Equal(three, Listing.Join(["圖片", "溫度", "上限"], language));
    }
}
