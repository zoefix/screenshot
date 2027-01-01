using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>
/// What the user wants of the assistants: which one, with which model, and that it may get their captures. Belongs to a single thread.
/// </summary>
/// <param name="look">
/// Finds out which of them there are, whether they can be used, and what they can think with. They are asked nothing that would count
/// towards a plan.
/// </param>
public sealed class AssistantSetup(
    PreferenceModel preferences, TranslationGuide guide, Func<CancellationToken, Task<IReadOnlyList<AssistantReport>>> look)
{
    private readonly Dictionary<string, AssistantReport> _reports = [];
    private CancellationTokenSource _turn = new();

    /// <summary>Something here is not as it was before.</summary>
    public event Action? Changed;

    /// <summary>What is known so far, by the identifier of the assistant.</summary>
    public IReadOnlyDictionary<string, AssistantReport> Reports => _reports;

    public bool IsLooking { get; private set; }

    /// <summary>The user has to agree before anything may go to this one.</summary>
    public AssistantFacts? AsksAbout { get; private set; }

    /// <summary>
    /// What it is going to think with then, if that is billed by use. Such a model may even be somewhere else than at the company of the
    /// assistant.
    /// </summary>
    public AssistantModel? Wanted { get; private set; }

    /// <summary>The one that is chosen.</summary>
    public AssistantFacts Assistant => guide.Facts.Assistant(preferences.Get(TranslationKey.Assistant));

    /// <summary>Null as long as nobody knows anything about the one that is chosen.</summary>
    public AssistantReport? Report => _reports.GetValueOrDefault(Assistant.Id);

    /// <summary>The user has agreed that it gets captures.</summary>
    public bool IsAllowed => ModelConsent.Of(preferences).Includes(Assistant.Consent);

    /// <summary>For tests, which have to know when it is over.</summary>
    internal Task Work { get; private set; } = Task.CompletedTask;

    private AssistantSettings Settings => TranslationKey.OfAssistant(Assistant.Id);

    // Looking

    /// <summary>Something may have been installed since the last time, so this looks again each time the page is opened.</summary>
    public void Open()
    {
        _turn.Cancel();
        _turn = new CancellationTokenSource();
        IsLooking = true;
        Changed?.Invoke();
        Work = Look(_turn.Token);
    }

    /// <summary>The page does not show any more.</summary>
    public void Leave()
    {
        _turn.Cancel();
        (IsLooking, AsksAbout, Wanted) = (false, null, null);
    }

    // Choosing

    /// <param name="assistant">The identifier of one of them.</param>
    public void Choose(string assistant)
    {
        (AsksAbout, Wanted) = (null, null);
        preferences.Set(TranslationKey.Assistant, assistant);
        Changed?.Invoke();
    }

    /// <summary>The user wants to use the one that is chosen.</summary>
    public void Use() => Ask(Chosen);

    public void Agree()
    {
        if (AsksAbout is not { } assistant) return;
        var wanted = Wanted;
        (AsksAbout, Wanted) = (null, null);
        ModelConsent.Add(preferences, assistant.Consent);
        if (wanted is not null) Take(wanted.Id);
        Changed?.Invoke();
    }

    public void Refuse()
    {
        if (AsksAbout is null) return;
        (AsksAbout, Wanted) = (null, null);
        Changed?.Invoke();
    }

    public void Stop()
    {
        ModelConsent.Remove(preferences, Assistant.Consent);
        Changed?.Invoke();
    }

    /// <summary>The model that the user has chosen. Null for the usual one, and for one that is gone.</summary>
    public AssistantModel? Chosen => Find(preferences.Get(Settings.Model));

    /// <summary>
    /// The identifier of what the list shows, empty for the usual one. While the user is asked about a model it is that one, and it goes
    /// back if they do not agree.
    /// </summary>
    public string Selected => Wanted?.Id ?? Chosen?.Id ?? "";

    /// <summary>Whether there is anything that it can think with. What costs extra it does not use by itself.</summary>
    public bool HasModel => Chosen is not null || Report?.Usual is not null;

    /// <summary>What it uses as long as nobody has chosen. Null when it does not say.</summary>
    public string? UsualModel => Report?.Usual is { } usual ? Find(usual.Model)?.Name ?? usual.Model : null;

    /// <summary>How hard the chosen model can think. Empty as long as none is chosen, or when there is nothing to choose.</summary>
    public IReadOnlyList<string> Efforts => Chosen?.Efforts ?? [];

    /// <summary>Empty for how hard the model thinks by itself.</summary>
    public string Effort => preferences.Get(Settings.Effort) is var effort && Efforts.Contains(effort) ? effort : "";

    /// <param name="model">The identifier of one of them, or nothing for the usual one.</param>
    public void ChooseModel(string model)
    {
        if (Find(model) is { IsPaid: true } found && found.Id != Chosen?.Id)
        {
            Ask(found);
            return;
        }
        Take(model);
        Changed?.Invoke();
    }

    public void ChooseEffort(string effort)
    {
        preferences.Set(Settings.Effort, effort);
        Changed?.Invoke();
    }

    // Steps

    private AssistantModel? Find(string id) => Report?.Models.FirstOrDefault(model => model.Id == id);

    private void Ask(AssistantModel? model)
    {
        (AsksAbout, Wanted) = (Assistant, model is { IsPaid: true } ? model : null);
        Changed?.Invoke();
    }

    private void Take(string model)
    {
        var settings = Settings;
        preferences.Set(settings.Model, model);
        if (!Efforts.Contains(preferences.Get(settings.Effort))) preferences.Set(settings.Effort, "");
    }

    private async Task Look(CancellationToken token)
    {
        try
        {
            var reports = await look(token);
            token.ThrowIfCancellationRequested();
            foreach (var report in reports) _reports[report.Assistant] = report;
            foreach (var assistant in guide.Facts.Assistants.Where(one => reports.All(report => report.Assistant != one.Id)))
            {
                _reports[assistant.Id] = new AssistantReport(assistant.Id, AssistantReport.Silence, [], null);
            }
            IsLooking = false;
            Changed?.Invoke();
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
            // Somebody looks again by now, or the page is gone.
        }
    }
}
