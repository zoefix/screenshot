using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>Which model, and how it works.</summary>
public sealed partial class ModelSetup
{
    /// <summary>For a model that nobody knows anything about. What it does not accept shows a test.</summary>
    private static readonly string[] s_usualEfforts = ["off", "low", "medium", "high"];

    public ModelChoice Choice => Settings is { } settings ? ModelChoice.Read(preferences.Get(settings.Model)) : ModelChoice.None;

    /// <summary>Nothing can be translated yet, and there is nothing to choose from either.</summary>
    public bool LacksModels => HasAnswered && Models.Count == 0 && Choice.IsNone;

    /// <summary>How long the chosen model can be asked to think. Empty if there is no choice.</summary>
    public IReadOnlyList<string> Efforts => EffortsOf(Choice);

    /// <summary>Null leaves it to the app.</summary>
    public string? Effort =>
        Settings is { } settings && preferences.Get(settings.Effort) is { } effort && Efforts.Contains(effort) ? effort : null;

    public void Choose(ModelChoice model)
    {
        if (Settings is not { } settings) return;
        Store(model);
        // What the last one could do may be something that this one refuses, or that nobody can see any more.
        if (preferences.Get(settings.Effort) is { } effort && !EffortsOf(model).Contains(effort)) preferences.Set(settings.Effort, null);
        Reconsider();
    }

    /// <summary>A model that is not on the list. Its name may still say what it can do.</summary>
    public void Choose(string name)
    {
        if (Way is not { } way) return;
        var id = name.Trim();
        var model = Models.FirstOrDefault(one => one.Id == id);
        if (model is null)
        {
            var bare = new ModelChoice(id, id, ModelTraits.Unknown);
            model = bare with { Traits = TranslationGuide.Traits(way.Access with { Model = bare }) };
        }
        Choose(model);
    }

    /// <summary>Changes how the model works. Whatever it has refused before gets another chance with that.</summary>
    /// <param name="wish">What the setting is about, one of <see cref="ModelWish"/>.</param>
    public void Change<T>(Func<ServiceSettings, Setting<T>> setting, T value, string wish)
    {
        if (Settings is not { } settings) return;
        preferences.Set(setting(settings), value);
        var choice = Choice;
        if (choice.Traits.Without.Contains(wish)) Store(choice with { Traits = choice.Traits.Forgetting(wish) });
        Reconsider();
    }

    private static IReadOnlyList<string> EffortsOf(ModelChoice model) => model.Traits.Efforts ?? s_usualEfforts;

    private void Store(ModelChoice model)
    {
        if (Settings is { } settings) preferences.Set(settings.Model, model.Text);
    }

    /// <summary>What was found out about the model before does not hold any more.</summary>
    private void Reconsider()
    {
        Seconds = null;
        if (Phase == ModelPhase.Failed) (Phase, Problem) = (ModelPhase.Idle, null);
        Changed?.Invoke();
    }

    /// <summary>Chooses one if nobody has done that yet, and learns from the list what there is to know about the chosen one.</summary>
    /// <param name="asked">The one that was chosen when somebody has asked for the list.</param>
    private void Compare(ModelChoice asked)
    {
        var choice = Choice;
        if (choice.IsNone)
        {
            if (ModelSearch.Suggest(Models) is { } suggested) Choose(suggested);
            return;
        }
        if (choice.Id != asked.Id || Models.FirstOrDefault(one => one.Id == choice.Id) is not { } listed) return;
        // The service may know more about it by now, or less than an attempt has shown.
        var (told, known) = (listed.Traits, choice.Traits);
        var model = listed with { Traits = new ModelTraits(told.Sees ?? known.Sees, told.Efforts ?? known.Efforts, known.Without) };
        if (model != choice) Choose(model);
    }
}
