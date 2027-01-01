using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Which model, how it works, and what a test of it finds out.</summary>
public sealed partial class ModelSetupTests
{
    /// <summary>The answer is about something that nobody sees any more.</summary>
    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Whatever_changes_meanwhile_is_not_tested(bool isAboutModel) => OneThread.Run(async () =>
    {
        var desk = new ScriptedDesk(_ => new ModelCheck([], null, new ModelTraits(null, null, [ModelWish.Temperature]), 1.5))
        {
            Pause = new TaskCompletionSource(),
        };
        var setup = Local(desk);
        setup.Choose("first");
        setup.Test();
        Assert.Equal(ModelPhase.Busy, setup.Phase);
        if (isAboutModel) setup.Choose("other");
        else setup.Change(settings => settings.Temperature, 0.3, ModelWish.Temperature);
        desk.Pause.SetResult();
        await setup.Work;
        Assert.Equal((ModelPhase.Idle, null), (setup.Phase, setup.Seconds));
        Assert.Empty(setup.Choice.Traits.Without);
    });

    /// <summary>Whoever does not want to wait for the list has chosen already when it comes.</summary>
    [Fact]
    public void A_choice_is_not_replaced_by_a_suggestion() => OneThread.Run(async () =>
    {
        var desk = new ScriptedDesk { Pause = new TaskCompletionSource() };
        var setup = Local(desk);
        setup.Connect();
        setup.Choose("own");
        desk.Pause.SetResult();
        await setup.Work;
        Assert.Equal(("own", ModelPhase.Ready), (setup.Choice.Id, setup.Phase));
    });

    [Fact]
    public async Task A_test_asks_for_the_chosen_model()
    {
        var desk = new ScriptedDesk(access => access.Model.Id == "gone"
            ? ScriptedDesk.Failed(ProblemKind.UnknownModel)
            : new ModelCheck([], null, new ModelTraits(null, null, [ModelWish.Image]), 1.5));
        var setup = Local(desk);
        setup.Choose(" gone ");
        setup.Test();
        await setup.Work;
        Assert.Equal((ProblemKind.UnknownModel, null), (setup.Problem?.Kind, setup.Seconds));
        setup.Choose("there");
        Assert.Equal(ModelPhase.Idle, setup.Phase);
        setup.Test();
        await setup.Work;
        Assert.Equal((ModelPhase.Ready, "there"), (setup.Phase, desk.Orders[^1].Access.Model.Id));
        // What was found out is there for the next translation.
        Assert.Equal(1.5, setup.Seconds);
        Check.Same([ModelWish.Image], setup.Choice.Traits.Without);
        setup.Change(settings => settings.SeesPicture, true, ModelWish.Image);
        Assert.Null(setup.Seconds);
        Assert.Empty(setup.Choice.Traits.Without);
    }

    /// <summary>Another page may have taken the consent back in the meantime.</summary>
    [Fact]
    public async Task Nothing_is_tested_without_the_consent()
    {
        var desk = new ScriptedDesk();
        var setup = Setup(desk);
        ModelConsent.Add(_preferences, OpenAi);
        await Connect(setup, "sk-1");
        ModelConsent.Remove(_preferences, OpenAi);
        var count = desk.Orders.Count;
        setup.Test();
        setup.Refresh();
        Assert.Equal(count, desk.Orders.Count);
    }

    [Fact]
    public void Another_model_is_not_asked_for_what_it_cannot_do()
    {
        var setup = Local(new ScriptedDesk());
        setup.Choose(Thinking("one", "low", "high", "max"));
        Think("max");
        Assert.Equal("max", setup.Effort);
        setup.Choose(Thinking("two", "off", "on"));
        Assert.Null(setup.Effort);
        Check.Same(["off", "on"], setup.Efforts);
        Assert.Null(_preferences.Get(s_ollama.Effort));
        setup.Choose(Thinking("three"));
        Assert.Empty(setup.Efforts);
        // Nobody knows anything about this one, and the name of the other one is enough.
        Think("on");
        setup.Choose("something-new");
        Assert.Null(_preferences.Get(s_ollama.Effort));
        Assert.Equal(ModelTraits.Unknown, setup.Choice.Traits);
        Check.Same(["off", "low", "medium", "high"], setup.Efforts);

        void Think(string effort) => setup.Change(settings => settings.Effort, effort, ModelWish.Effort);

        static ModelChoice Thinking(string id, params string[] efforts) => new(id, id, new ModelTraits(null, efforts, []));
    }

    [Fact]
    public async Task The_list_remembers_what_the_model_refuses()
    {
        var setup = Local(new ScriptedDesk());
        setup.Choose(new ModelChoice("small-flash", "small-flash", new ModelTraits(null, null, [ModelWish.Temperature])));
        await Connect(setup);
        Assert.Equal(
            new ModelChoice("small-flash", "Small", new ModelTraits(true, ["off", "low"], [ModelWish.Temperature])), setup.Choice);
    }

    /// <summary>The list of Ollama only has names, and a test has found out more than that.</summary>
    [Fact]
    public async Task A_list_that_says_less_takes_nothing_away()
    {
        var traits = new ModelTraits(false, ["off", "on"], []);
        var setup = Local(new ScriptedDesk(access => access.Model.IsNone
            ? new ModelCheck([ScriptedDesk.Named("gemma")], null, null, null)
            : new ModelCheck([], null, traits, 1)));
        setup.Choose(ScriptedDesk.Named("gemma"));
        setup.Test();
        await setup.Work;
        setup.Change(settings => settings.Effort, "on", ModelWish.Effort);
        setup.Refresh();
        await setup.Work;
        Check.Same(["gemma"], setup.Models.Select(model => model.Id));
        Assert.Equal((traits, "on"), (setup.Choice.Traits, setup.Effort));
    }
}
