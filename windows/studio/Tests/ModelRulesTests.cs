using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class ModelChoiceTests
{
    [Theory]
    [InlineData("")]
    [InlineData("nonsense")]
    [InlineData("[]")]
    [InlineData("""{"name":"Moon"}""")]
    [InlineData("""{"id":5,"name":"Moon"}""")]
    public void Nonsense_is_no_model(string text) => Assert.True(ModelChoice.Read(text).IsNone);

    [Fact]
    public void Is_kept_with_everything_that_is_known()
    {
        var model = new ModelChoice("moon", "Mond – 月", new ModelTraits(false, [], [ModelWish.Image, "stream"]));
        Assert.Equal(model, ModelChoice.Read(model.Text));
        Assert.Equal("", ModelChoice.None.Text);
        // The app for macOS leaves out what nobody knows.
        Assert.Equal(ModelTraits.Unknown, ModelChoice.Read("""{"id":"moon","name":"Moon"}""").Traits);
    }

    [Fact]
    public void What_a_model_has_refused_gets_another_chance()
    {
        var traits = new ModelTraits(null, null, [ModelWish.Image, ModelWish.Effort, "stream"]);
        Assert.False(traits.MaySee);
        Assert.True(traits.Forgetting(ModelWish.Image).MaySee);
        Check.Same(["translation.wish.image", "translation.wish.effort"], TranslationWords.Refused(traits));
        Assert.NotEqual(traits, traits.Forgetting(ModelWish.Effort));
    }
}

public sealed class ModelSearchTests
{
    private static readonly ModelChoice[] s_models =
    [
        new("openai/gpt-5.4-mini", "GPT-5.4 mini", ModelTraits.Unknown), new("openai/gpt-6-luna", "GPT-6 Luna", ModelTraits.Unknown),
    ];

    [Theory]
    [InlineData("", 2)]
    [InlineData("gpt54", 1)]
    [InlineData("LUNA  gpt", 1)]
    [InlineData("openai/gpt-6", 1)]
    [InlineData("-", 2)]
    [InlineData("claude", 0)]
    public void Finds_models_however_they_are_written(string query, int count) =>
        Assert.Equal(count, ModelSearch.Find(query, s_models).Count);

    [Theory]
    [InlineData(" my-model ", "my-model")]
    [InlineData("openai/gpt-6-luna", null)]
    [InlineData("two words", null)]
    [InlineData("  ", null)]
    public void Any_name_can_be_used(string query, string? name) => Assert.Equal(name, ModelSearch.Other(query, s_models));

    [Theory]
    [InlineData("claude-opus-5-6 claude-haiku-5-5 claude-haiku-4-5", "claude-haiku-5-5")]
    [InlineData("a b", "a")]
    [InlineData("", null)]
    public void Suggests_one_that_is_fast(string models, string? name)
    {
        ModelChoice[] all = [.. models.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(ScriptedDesk.Named)];
        Assert.Equal(name, ModelSearch.Suggest(all)?.Id);
    }
}

public sealed class ModelConsentTests
{
    [Fact]
    public void Is_about_one_computer_each()
    {
        var preferences = new Bench().Preferences;
        ModelConsent.Add(preferences, "API.example.com");
        ModelConsent.Add(preferences, "assistant/codex");
        ModelConsent.Add(preferences, "api.example.com");
        ModelConsent.Add(preferences, "");
        Assert.Equal("api.example.com\nassistant/codex", preferences.Get(TranslationKey.Consent));
        var consent = ModelConsent.Of(preferences);
        Assert.Equal((true, false), (consent.Includes("Api.Example.com"), consent.Includes("example.com")));
        ModelConsent.Remove(preferences, "API.example.com");
        Check.Same(["assistant/codex"], ModelConsent.Of(preferences).Hosts);
    }
}

public sealed class GlossaryTests
{
    private readonly PreferenceModel _preferences = new Bench().Preferences;

    private IReadOnlyList<GlossaryEntry> Entries => Glossary.Of(_preferences).Entries;

    [Fact]
    public void Each_word_is_there_once()
    {
        Assert.Empty(Entries);
        Assert.True(Glossary.Put(_preferences, " Aurora ", ""));
        Assert.True(Glossary.Put(_preferences, "build", "版本"));
        Assert.True(Glossary.Put(_preferences, "aurora", "極光"));
        Check.Same([new GlossaryEntry("aurora", "極光"), new GlossaryEntry("build", "版本")], Entries);
        // Without a translation the word stays as it is.
        Assert.True(Glossary.Put(_preferences, "build", "  "));
        Assert.Equal(new GlossaryEntry("build", null), Entries[1]);
        Assert.False(Glossary.Put(_preferences, "  ", "x"));
        Glossary.Remove(_preferences, "aurora");
        Assert.Equal("build", Assert.Single(Entries).Word);
    }

    [Fact]
    public void There_is_room_for_two_hundred()
    {
        for (var number = 0; number < 200; number++) Assert.True(Glossary.Put(_preferences, $"word {number}", ""));
        Assert.False(Glossary.Put(_preferences, "one more", ""));
        Assert.True(Glossary.Put(_preferences, "word 7", "seven"));
        Assert.Equal(200, Entries.Count);
    }

    [Theory]
    [InlineData("hello")]
    [InlineData("{}")]
    [InlineData("""[{"translation":"x"}]""")]
    public void A_text_that_makes_no_sense_is_an_empty_one(string text)
    {
        _preferences.Set(TranslationKey.Glossary, text);
        Assert.Empty(Entries);
    }
}
