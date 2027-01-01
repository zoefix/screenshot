using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same cases as the tests of the app for macOS (ModelSetupTests.swift), and with what is different on Windows.</summary>
public sealed partial class ModelSetupTests
{
    private const string OpenAi = "api.openai.com";

    private static readonly ServiceSettings s_openAi = TranslationKey.OfService("openai");
    private static readonly ServiceSettings s_custom = TranslationKey.OfService("custom");
    private static readonly ServiceSettings s_ollama = TranslationKey.OfService("ollama");

    private readonly PreferenceModel _preferences = new Bench().Preferences;

    private ModelSetup Setup(ScriptedDesk desk, TranslationEngine engine = TranslationEngine.Cloud)
    {
        _preferences.Set(TranslationKey.Engine, engine);
        return new ModelSetup(_preferences, new TranslationGuide("TW"), desk);
    }

    private ModelSetup Local(ScriptedDesk desk) => Setup(desk, TranslationEngine.Local);

    /// <summary>With a service whose address comes from the user.</summary>
    private ModelSetup Custom(ScriptedDesk desk)
    {
        _preferences.Set(TranslationKey.CloudService, "custom");
        return Setup(desk);
    }

    private static async Task Open(ModelSetup setup)
    {
        setup.Open();
        await setup.Work;
    }

    private static async Task Connect(ModelSetup setup, string key = "")
    {
        setup.TypedKey = key;
        setup.Connect();
        await setup.Work;
    }

    private bool IsAllowed(string host) => ModelConsent.Of(_preferences).Includes(host);

    [Fact]
    public async Task Nothing_leaves_before_the_user_agrees()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        await Open(setup);
        Assert.Equal((false, false), (setup.IsConnected, setup.HasKey));
        await Connect(setup, "  \"sk-1\"\n");
        Assert.Equal(OpenAi, setup.AsksAboutHost);
        Check.Same([KeyAction.Look], desk.Orders.Select(order => order.Action));
        setup.Agree();
        await setup.Work;
        Assert.Equal((true, ModelPhase.Ready, ""), (setup.IsConnected, setup.Phase, setup.TypedKey));
        Assert.Equal("sk-1", Assert.Single(desk.Keys).Value);
        // A small and fast one, unless the user wants another.
        Assert.Equal("small-flash", setup.Choice.Id);
        Check.Same(["off", "low"], setup.Efforts);
    }

    [Fact]
    public async Task Whoever_does_not_agree_keeps_what_they_have_typed()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        await Connect(setup, "sk-1");
        setup.Refuse();
        Assert.Equal((null, "sk-1", false), (setup.AsksAboutHost, setup.TypedKey, setup.IsConnected));
        Assert.Empty(desk.Orders);
        setup.Agree();
        Assert.False(IsAllowed(OpenAi));
    }

    [Fact]
    public async Task A_wrong_key_is_not_kept()
    {
        var desk = new ScriptedDesk(_ => ScriptedDesk.Failed(ProblemKind.BadKey));
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        Assert.Equal((ModelPhase.Failed, ProblemKind.BadKey, false), (setup.Phase, setup.Problem?.Kind, setup.IsConnected));
        Assert.Empty(desk.Keys);
        // Nobody can see what is wrong with it, and another one must not be typed behind it.
        Assert.Equal(("", false), (setup.TypedKey, setup.CanConnect));
    }

    [Fact]
    public void The_field_is_empty_as_soon_as_the_key_was_sent() => OneThread.Run(async () =>
    {
        var desk = new ScriptedDesk { Pause = new TaskCompletionSource() };
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        setup.TypedKey = "sk-1";
        setup.Connect();
        Assert.Equal((ModelPhase.Busy, "", false), (setup.Phase, setup.TypedKey, setup.CanConnect));
        desk.Pause.SetResult();
        await setup.Work;
        Assert.True(setup.IsConnected);
    });

    [Fact]
    public async Task Nobody_types_a_key_twice_because_of_the_network()
    {
        var isOnline = false;
        var desk = new ScriptedDesk(_ =>
            isOnline ? new ModelCheck(ScriptedDesk.Models, null, null, null) : ScriptedDesk.Failed(ProblemKind.Unreachable));
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        Assert.Equal((ModelPhase.Failed, "", true), (setup.Phase, setup.TypedKey, setup.CanConnect));
        isOnline = true;
        setup.Connect();
        await setup.Work;
        Assert.True(setup.IsConnected);
        Assert.Equal("sk-1", desk.Keys[OpenAi]);

        // But whoever leaves the page has to, because nobody would know any more that there is one.
        isOnline = false;
        setup.Disconnect();
        await setup.Work;
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        setup.Leave();
        Assert.False(setup.CanConnect);
    }

    [Fact]
    public async Task A_key_that_Windows_does_not_keep_is_no_connection()
    {
        var setup = Setup(new ScriptedDesk { Obeys = (false, true) });
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        Assert.Equal((ModelPhase.Unkept, false, true), (setup.Phase, setup.IsConnected, setup.CanConnect));
        Assert.True(setup.Choice.IsNone);
    }

    [Fact]
    public async Task Another_address_needs_another_agreement_and_another_key()
    {
        var setup = Setup(new ScriptedDesk());
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        Assert.True(setup.IsConnected);
        _preferences.Set(s_openAi.Endpoint, "https://elsewhere.example/v1");
        await Open(setup);
        Assert.Equal((false, false), (setup.IsConnected, setup.HasKey));
        Assert.Empty(setup.Models);
    }

    [Fact]
    public async Task A_model_on_this_computer_needs_neither()
    {
        var desk = new ScriptedDesk();
        var setup = Local(desk);
        await Open(setup);
        Assert.Equal((false, true), (setup.IsConnected, setup.CanConnect));
        await Connect(setup);
        Assert.Null(setup.AsksAboutHost);
        Assert.Equal((true, ModelPhase.Ready), (setup.IsConnected, setup.Phase));
        Assert.Empty(desk.Keys);
        Assert.Equal("small-flash", setup.Choice.Id);
    }

    [Fact]
    public async Task A_program_on_another_computer_is_like_any_other_service()
    {
        var setup = Local(new ScriptedDesk());
        _preferences.Set(s_ollama.Endpoint, "https://models.example.com/v1");
        await Connect(setup);
        Assert.Equal("models.example.com", setup.AsksAboutHost);
    }

    [Fact]
    public async Task An_address_that_is_none_is_refused_at_once()
    {
        var desk = new ScriptedDesk();
        var setup = Custom(desk);
        _preferences.Set(s_custom.Endpoint, "nonsense");
        await Connect(setup);
        Assert.Equal((ModelPhase.Failed, ProblemKind.BadAddress), (setup.Phase, setup.Problem?.Kind));
        Assert.Empty(desk.Orders);
    }

    [Fact]
    public async Task Disconnecting_takes_everything_back()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        setup.Disconnect();
        await setup.Work;
        Assert.Equal((false, false), (setup.IsConnected, IsAllowed(OpenAi)));
        Assert.Empty(desk.Keys);
    }

    /// <summary>Without a key there is nothing but the model that could tell.</summary>
    [Fact]
    public async Task A_model_on_this_computer_can_be_left_as_well()
    {
        var setup = Local(new ScriptedDesk());
        await Connect(setup);
        Assert.True(setup.IsConnected);
        setup.Disconnect();
        await setup.Work;
        Assert.Equal((false, true), (setup.IsConnected, setup.Choice.IsNone));
    }

    [Fact]
    public async Task A_wrong_key_can_be_replaced()
    {
        var setup = Custom(new ScriptedDesk(access => access.Key == "sk-2"
            ? new ModelCheck([ScriptedDesk.Named("a")], null, null, null)
            : ScriptedDesk.Failed(ProblemKind.BadKey)));
        _preferences.Set(s_custom.Endpoint, "https://example.com/v1");
        _preferences.Set(s_custom.Model, ScriptedDesk.Named("chosen").Text);
        ModelConsent.Add(_preferences, "example.com");
        await Connect(setup, "sk-1");
        Assert.Equal((ProblemKind.BadKey, false), (setup.Problem?.Kind, setup.IsConnected));
        await Connect(setup, "sk-2");
        Assert.Equal((true, ModelPhase.Ready, "chosen"), (setup.IsConnected, setup.Phase, setup.Choice.Id));
    }

    /// <summary>A screen reader presses a button without taking the keyboard away from the field.</summary>
    [Fact]
    public async Task What_is_typed_counts_without_the_Enter_key()
    {
        var desk = new ScriptedDesk();
        var setup = Custom(desk);
        ModelConsent.Add(_preferences, "example.com");
        await Open(setup);
        setup.Draft = () => _preferences.Set(s_custom.Endpoint, "https://example.com/v1");
        setup.TypedKey = "sk-1";
        setup.Connect();
        // The page notices that there is another address.
        setup.Open();
        await setup.Work;
        Assert.Equal((true, true), (setup.IsConnected, setup.HasOwnAddress));
        Assert.Null(setup.Draft);
        Assert.Equal("sk-1", desk.Keys["example.com"]);
    }

    /// <summary>Nobody has agreed yet to an address that was typed a moment ago.</summary>
    [Fact]
    public async Task The_question_about_a_new_address_stays()
    {
        var desk = new ScriptedDesk();
        var setup = Custom(desk);
        await Open(setup);
        setup.TypedKey = "sk-1";
        setup.Draft = () => _preferences.Set(s_custom.Endpoint, "https://example.com/v1");
        setup.Connect();
        // The page notices that there is another address.
        await Open(setup);
        Assert.Equal(("example.com", "sk-1", false), (setup.AsksAboutHost, setup.TypedKey, setup.IsConnected));
        setup.Agree();
        await setup.Work;
        Assert.True(setup.IsConnected);
        Assert.Equal("sk-1", desk.Keys["example.com"]);
        // What is wrong with an address stays as well.
        setup.Draft = () => _preferences.Set(s_custom.Endpoint, "nonsense");
        setup.Connect();
        await Open(setup);
        Assert.Equal(ProblemKind.BadAddress, setup.Problem?.Kind);
    }

    [Fact]
    public async Task A_draft_belongs_to_its_service()
    {
        var setup = Local(new ScriptedDesk());
        await Open(setup);
        setup.Draft = () => setup.Change(settings => settings.Limit, 5_000, ModelWish.Limit);
        _preferences.Set(TranslationKey.LocalService, "lmstudio");
        setup.Open();
        await Connect(setup);
        Assert.True(setup.IsConnected);
        Assert.Null(setup.Draft);
        Assert.Null(_preferences.Get(TranslationKey.OfService("lmstudio").Limit));
        // Another protocol is no other service: whoever is still typing the address goes on with that.
        _preferences.Set(TranslationKey.Engine, TranslationEngine.Cloud);
        _preferences.Set(TranslationKey.CloudService, "custom");
        setup.Open();
        setup.Draft = () => _preferences.Set(s_custom.Endpoint, "https://example.com/v1");
        _preferences.Set(s_custom.Protocol, "messages");
        setup.Open();
        setup.Connect();
        Assert.Equal((true, "example.com"), (setup.HasOwnAddress, setup.AsksAboutHost));
    }

    /// <summary>Ollama is there, but nobody has got a model for it yet.</summary>
    [Fact]
    public async Task A_service_without_models_is_connected_all_the_same()
    {
        var setup = Local(new ScriptedDesk(_ => new ModelCheck([], null, null, null)));
        await Open(setup);
        Assert.Equal((false, false), (setup.IsConnected, setup.LacksModels));
        await Connect(setup);
        Assert.Equal((true, ModelPhase.Ready, true), (setup.IsConnected, setup.Phase, setup.LacksModels));
        // The name of one is enough.
        setup.Choose("gemma");
        Assert.Equal(("gemma", false), (setup.Choice.Id, setup.LacksModels));
        setup.Disconnect();
        await setup.Work;
        Assert.Equal((false, ModelPhase.Idle), (setup.IsConnected, setup.Phase));
    }

    /// <summary>Among the services that may receive captures, only the consent is taken back.</summary>
    [Fact]
    public async Task A_key_that_is_kept_is_enough()
    {
        var setup = Setup(new ScriptedDesk());
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        ModelConsent.Remove(_preferences, OpenAi);
        Assert.Equal((false, "", true, true), (setup.IsConnected, setup.TypedKey, setup.KnowsKey, setup.CanConnect));
        setup.Connect();
        setup.Agree();
        await setup.Work;
        Assert.Equal((true, ModelPhase.Ready), (setup.IsConnected, setup.Phase));
    }

    [Fact]
    public async Task A_key_that_cannot_be_deleted_is_no_secret()
    {
        var setup = Setup(new ScriptedDesk { Obeys = (true, false) });
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        setup.Disconnect();
        await setup.Work;
        Assert.Equal((false, ModelPhase.Undeleted, true), (setup.IsConnected, setup.Phase, setup.CanConnect));
        // The user has looked at another page.
        await Open(setup);
        Assert.Equal(ModelPhase.Undeleted, setup.Phase);
    }

    /// <summary>Somebody has pasted something else than a key.</summary>
    [Fact]
    public async Task A_key_that_is_far_too_long_goes_nowhere()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, new string('k', 2_561));
        Assert.Equal(ProblemKind.BadKey, setup.Problem?.Kind);
        Assert.Empty(desk.Orders);
        await Connect(setup, $" {new string('k', 2_560)}\n");
        Assert.Equal((true, ModelPhase.Ready), (setup.IsConnected, setup.Phase));
    }

    [Fact]
    public async Task Another_protocol_is_asked_again()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        var settings = TranslationKey.OfService("deepseek");
        _preferences.Set(TranslationKey.CloudService, "deepseek");
        _preferences.Set(settings.Protocol, "messages");
        ModelConsent.Add(_preferences, "api.deepseek.com");
        await Connect(setup, "sk-1");
        Assert.True(setup.IsConnected);
        Assert.Equal("messages", desk.Orders[^1].Access.Protocol);
        // The same company, and the same key.
        _preferences.Set(settings.Protocol, null);
        await Open(setup);
        Assert.Equal((true, ModelPhase.Ready), (setup.IsConnected, setup.Phase));
        Assert.Equal("https://api.deepseek.com/v1", desk.Orders[^1].Access.Endpoint);
    }

    [Fact]
    public async Task Whoever_comes_back_is_still_connected()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        setup.Leave();
        var count = desk.Orders.Count;
        await Open(setup);
        Assert.Equal((true, count), (setup.IsConnected, desk.Orders.Count));
        Assert.Equal(2, setup.Models.Count);
    }

    [Fact]
    public async Task Only_what_somebody_waits_for_is_told()
    {
        var told = 0;
        var setup = Setup(new ScriptedDesk());
        setup.Finished += () => told++;
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        Assert.Equal(1, told);
        _preferences.Set(TranslationKey.CloudService, "kimi");
        await Open(setup);
        _preferences.Set(TranslationKey.CloudService, "openai");
        await Open(setup);
        Assert.Equal((true, ModelPhase.Ready, 1), (setup.IsConnected, setup.Phase, told));
    }
}
