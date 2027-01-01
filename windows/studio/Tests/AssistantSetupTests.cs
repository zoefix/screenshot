using System.Text.Json;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same cases as the tests of the app for macOS (AssistantSetupTests.swift).</summary>
public sealed class AssistantSetupTests
{
    private static readonly AssistantReport s_codex = new(
        "codex", null,
        [new AssistantModel("gpt-6-luna", "GPT-6-Luna", ["low", "high"], "low"), new AssistantModel("gpt-5", "GPT-5", [])],
        new AssistantPick("gpt-6-luna", "low"));

    /// <summary>Somebody else gets the texts with the first one, and the other two are part of a plan.</summary>
    private static readonly AssistantModel[] s_qwen =
    [
        new("openrouter.ai/qwen4-max", "qwen4-max", ["high"], null, "openrouter.ai", true),
        new("qwen4-max", "qwen4-max", [], null, "Token Plan"), new("glm-5.3", "glm-5.3", []),
    ];

    private readonly PreferenceModel _preferences = new Bench().Preferences;

    private AssistantSetup Setup(params IReadOnlyList<AssistantReport> known) =>
        new(_preferences, new TranslationGuide("TW"), _ => Task.FromResult(known));

    private async Task<AssistantSetup> Opened(string assistant, params IReadOnlyList<AssistantReport> known)
    {
        var setup = Setup(known);
        setup.Choose(assistant);
        setup.Open();
        await setup.Work;
        return setup;
    }

    private IReadOnlyList<string> Allowed => ModelConsent.Of(_preferences).Hosts;

    [Fact]
    public void Every_assistant_gets_an_answer() => OneThread.Run(async () =>
    {
        var answer = new TaskCompletionSource<IReadOnlyList<AssistantReport>>();
        var setup = new AssistantSetup(_preferences, new TranslationGuide("TW"), token => answer.Task.WaitAsync(token));
        setup.Open();
        Assert.Equal((true, null), (setup.IsLooking, setup.Report));
        answer.SetResult([s_codex, new AssistantReport("agy", "login", [], null)]);
        await setup.Work;
        Assert.False(setup.IsLooking);
        Assert.Same(s_codex, setup.Report);
        Assert.Equal("login", setup.Reports["agy"].TroubleText);
        // Nobody has said anything about these.
        Assert.Equal(("other", "other"), (setup.Reports["dsh"].TroubleText, setup.Reports["qwen"].TroubleText));
        Assert.Equal("GPT-6-Luna", setup.UsualModel);
    });

    [Fact]
    public void Nobody_looks_any_more_when_the_page_is_gone() => OneThread.Run(async () =>
    {
        var answer = new TaskCompletionSource<IReadOnlyList<AssistantReport>>();
        var setup = new AssistantSetup(_preferences, new TranslationGuide("TW"), token => answer.Task.WaitAsync(token));
        setup.Open();
        setup.Leave();
        answer.SetResult([s_codex]);
        await setup.Work;
        Assert.False(setup.IsLooking);
        Assert.Empty(setup.Reports);
    });

    [Fact]
    public void Nothing_is_sent_without_the_consent()
    {
        var setup = Setup(s_codex);
        setup.Choose("codex");
        Assert.False(setup.IsAllowed);
        setup.Use();
        Assert.Equal(("codex", false), (setup.AsksAbout?.Id, setup.IsAllowed));
        // The user has changed their mind.
        setup.Choose("qwen");
        setup.Agree();
        Assert.Empty(Allowed);
        setup.Choose("codex");
        setup.Use();
        setup.Refuse();
        Assert.Null(setup.AsksAbout);
        setup.Use();
        setup.Agree();
        Assert.True(setup.IsAllowed);
        Check.Same(["assistant/codex"], Allowed);
        setup.Choose("dsh");
        // It is for one of them only.
        Assert.False(setup.IsAllowed);
        setup.Choose("codex");
        setup.Stop();
        Assert.False(setup.IsAllowed);
    }

    [Fact]
    public async Task An_effort_belongs_to_its_model()
    {
        var setup = await Opened("codex", s_codex);
        Assert.Empty(setup.Efforts);
        setup.ChooseModel("gpt-6-luna");
        Check.Same(["low", "high"], setup.Efforts);
        setup.ChooseEffort("high");
        Assert.Equal("high", _preferences.Get(TranslationKey.OfAssistant("codex").Effort));
        setup.ChooseModel("gpt-5");
        Assert.Empty(setup.Efforts);
        Assert.Equal(("", ""), (setup.Effort, _preferences.Get(TranslationKey.OfAssistant("codex").Effort)));
    }

    [Fact]
    public async Task A_model_of_somebody_else_needs_a_consent_of_its_own()
    {
        var setup = await Opened("qwen", new AssistantReport("qwen", null, s_qwen, new AssistantPick("qwen4-max", null)));
        setup.Use();
        Assert.Equal(("qwen", null), (setup.AsksAbout?.Id, setup.Wanted));
        setup.Agree();
        setup.ChooseModel("glm-5.3");
        Assert.Equal((true, "glm-5.3"), (setup.IsAllowed, setup.Selected));
        Assert.Null(setup.AsksAbout);

        setup.ChooseModel(s_qwen[0].Id);
        Assert.Equal("openrouter.ai", setup.Wanted?.Server);
        // Nothing changes before the user agrees.
        Assert.Equal((s_qwen[0].Id, "glm-5.3"), (setup.Selected, setup.Chosen?.Id));
        setup.Refuse();
        setup.Agree();
        Assert.Equal("glm-5.3", setup.Selected);
        setup.ChooseModel(s_qwen[0].Id);
        setup.Agree();
        Assert.Equal((true, s_qwen[0]), (setup.IsAllowed, setup.Chosen));
        Check.Same(["high"], setup.Efforts);

        // Whoever begins again has to hear once more where the texts go.
        setup.Stop();
        setup.Use();
        Assert.Same(s_qwen[0], setup.Wanted);
        setup.Agree();
        setup.ChooseModel("");
        Assert.Null(setup.AsksAbout);
        Assert.Equal(("", true), (setup.Selected, setup.HasModel));
    }

    [Fact]
    public async Task Nothing_is_used_unasked_if_everything_costs_extra()
    {
        var setup = await Opened("qwen", new AssistantReport("qwen", null, [s_qwen[0]], null));
        Assert.Equal((false, null), (setup.HasModel, setup.UsualModel));
        setup.ChooseModel(s_qwen[0].Id);
        Assert.Equal((false, false, "openrouter.ai"), (setup.HasModel, setup.IsAllowed, setup.Wanted?.By));
        setup.Agree();
        Assert.Equal((true, true), (setup.HasModel, setup.IsAllowed));
        Assert.Equal(s_qwen[0].Id, _preferences.Get(TranslationKey.OfAssistant("qwen").Model));
    }

    [Fact]
    public void What_costs_extra_is_marked()
    {
        Assert.Equal("qwen4-max – openrouter.ai, billed", s_qwen[0].Title("billed"));
        Assert.Equal("qwen4-max – Token Plan", s_qwen[1].Title("billed"));
        Assert.Equal("glm-5.3", s_qwen[2].Title("billed"));
        Assert.Null(s_qwen[1].Server);
    }

    /// <summary>What the program says that asks them, see core/screenshot-assistants/src/look.rs.</summary>
    [Fact]
    public void Reports_are_read()
    {
        var report = Read(
            """
            {"assistant":"dsh","models":[{"by":"API","effort":"high","efforts":["off","high"],"id":"deepseek-official/x","name":"X",
            "paid":true}],"usual":{"effort":"off","model":"deepseek-official/x"}}
            """);
        Assert.Equal(("dsh", null, new AssistantPick("deepseek-official/x", "off")), (report.Assistant, report.Trouble, report.Usual));
        var model = Assert.Single(report.Models);
        Assert.Equal(("X", "high", "API", true), (model.Name, model.Effort, model.By, model.IsPaid));
        Check.Same(["off", "high"], model.Efforts);
        Assert.Equal("missing", Read("""{"assistant":"agy","trouble":"missing","models":[]}""").TroubleText);
        // This one is too seldom for texts of its own.
        Assert.Equal("other", Read("""{"assistant":"agy","trouble":"slow"}""").TroubleText);
    }

    private static AssistantReport Read(string json)
    {
        using var document = JsonDocument.Parse(json);
        return AssistantReport.Read(document.RootElement);
    }
}
