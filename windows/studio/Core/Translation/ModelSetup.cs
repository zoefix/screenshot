using System.Text;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

public enum ModelPhase
{
    Idle,
    Busy,

    /// <summary>The service has answered, or the chosen model has translated something.</summary>
    Ready,

    /// <summary>There is a <see cref="ModelSetup.Problem"/>.</summary>
    Failed,

    /// <summary>The service accepts the key, but Windows has not kept it.</summary>
    Unkept,

    /// <summary>Windows has not deleted the key.</summary>
    Undeleted,
}

/// <summary>Whatever leads somewhere else than before.</summary>
public readonly record struct ModelPlace(string Service, string Protocol, string Endpoint)
{
    internal static ModelPlace Of(ModelAccess access) => new(access.Service, access.Protocol, access.Endpoint);
}

/// <summary>
/// Connects a service: asks the user for the consent, tries the key, has it kept, and gets the models to choose from. What can be chosen
/// about a model is in a part of its own, like the single steps. Belongs to a single thread.
/// </summary>
public sealed partial class ModelSetup(PreferenceModel preferences, TranslationGuide guide, IKeyDesk desk)
{
    /// <summary>In bytes. Windows keeps no longer ones, and no service has any.</summary>
    private const int LongestKey = 2_560;

    private CancellationTokenSource _turn = new();
    private string _typed = "";

    /// <summary>The key that was sent last, for as long as the service has neither accepted nor refused it.</summary>
    private string _sent = "";

    /// <summary>The address that everything here is about.</summary>
    private ModelPlace? _place;

    /// <summary>The user waits for what comes of it, unlike when the settings have only been opened.</summary>
    private bool _isAwaited;

    /// <summary>Something here is not as it was before.</summary>
    public event Action? Changed;

    /// <summary>Whatever the user has waited for is over, for those who do not see it.</summary>
    public event Action? Finished;

    public ModelPhase Phase { get; private set; }

    /// <summary>Only while the phase is <see cref="ModelPhase.Failed"/>.</summary>
    public ModelProblem? Problem { get; private set; }

    /// <summary>The youngest ones first, as far as the service says how old they are.</summary>
    public IReadOnlyList<ModelChoice> Models { get; private set; } = [];

    /// <summary>The service has said which ones there are, even if there are none.</summary>
    public bool HasAnswered { get; private set; }

    /// <summary>For the address that is set. Null until somebody has looked.</summary>
    public bool? HasKey { get; private set; }

    /// <summary>How long the chosen model has needed for a few words. Null until it was tested.</summary>
    public double? Seconds { get; private set; }

    /// <summary>The user has to agree before anything may go to this computer.</summary>
    public string? AsksAboutHost { get; private set; }

    /// <summary>
    /// Stores what the user has typed into another field without finishing it. Whoever presses a button is done with it, but a screen
    /// reader presses buttons without taking the keyboard away from the field.
    /// </summary>
    public Action? Draft { get; set; }

    /// <summary>What is in the field for the key. It is empty as soon as the key was sent, and nobody gets to see it again.</summary>
    public string TypedKey
    {
        get => _typed;
        set
        {
            if (_typed == value) return;
            _typed = value;
            Changed?.Invoke();
        }
    }

    /// <summary>For tests, which have to know when it is over.</summary>
    internal Task Work { get; private set; } = Task.CompletedTask;

    // What there is

    /// <summary>Null when no service is asked.</summary>
    public ServiceFacts? Service => preferences.Get(TranslationKey.Engine) switch
    {
        TranslationEngine.Cloud => guide.Facts.Service(preferences.Get(TranslationKey.CloudService), isLocal: false),
        TranslationEngine.Local => guide.Facts.Service(preferences.Get(TranslationKey.LocalService), isLocal: true),
        _ => null,
    };

    /// <summary>The way that the settings lead. Null when no service is asked.</summary>
    public ModelWay? Way => Service is { } service ? guide.Way(service.Id, preferences) : null;

    /// <summary>The settings of the service.</summary>
    private ServiceSettings? Settings => Service is { } service ? TranslationKey.OfService(service.Id) : null;

    /// <summary>The user has agreed, and there is a key if one is needed.</summary>
    public bool IsConnected
    {
        get
        {
            if (Service is not { } service || Way is not { } way || !HasConsent(way)) return false;
            // The user needs the field to put in another one.
            if (Phase == ModelPhase.Unkept || Problem is { IsAboutKey: true }) return false;
            return HasKey == true || (!service.NeedsKey && (!Choice.IsNone || HasAnswered));
        }
    }

    /// <summary>A key was typed or is kept, or nobody asks for one.</summary>
    public bool CanConnect => Phase != ModelPhase.Busy && (_typed.Length > 0 || KnowsKey || Service is { NeedsKey: false });

    /// <summary>There is a key already, although nobody gets to see it.</summary>
    public bool KnowsKey => HasKey == true || _sent.Length > 0;

    /// <summary>The user has set another address than the usual one.</summary>
    public bool HasOwnAddress => Settings is { } settings && preferences.Get(settings.Endpoint).Length > 0;

    // Connecting

    /// <summary>Changes the way to the service, such as its address. <see cref="Open"/> finds out what there is then.</summary>
    public void Lead<T>(Func<ServiceSettings, Setting<T>> setting, T value)
    {
        if (Settings is { } settings) preferences.Set(setting(settings), value);
    }

    /// <summary>Another service or another address, or the page has only just been opened. Finds out what is known about it.</summary>
    public void Open()
    {
        var way = Way;
        ModelPlace? now = way is null ? null : ModelPlace.Of(way.Access);
        // Whoever has connected this very address goes on with that.
        if (now == _place && Phase is ModelPhase.Busy or ModelPhase.Ready) return;
        // What was typed and said belongs to its address, and the page may notice only now that `Connect` has gone there.
        if (now != _place) (_typed, _sent, AsksAboutHost) = ("", "", null);
        if (now?.Service != _place?.Service) Draft = null;
        MoveTo(now);
        _isAwaited = false;
        Changed?.Invoke();
        if (way is null) return;
        Run(async token =>
        {
            HasKey = (await Ask(KeyAction.Look, way.Access, token))?.IsKept ?? false;
            if (Phase == ModelPhase.Undeleted && HasKey == false) Phase = ModelPhase.Idle;
            if (IsConnected) await GetModels(way.Access, token);
            else Changed?.Invoke();
        });
    }

    /// <summary>The page does not show any more. What has begun goes on, but nobody can go on typing.</summary>
    public void Leave() => (_typed, _sent, AsksAboutHost, Draft) = ("", "", null, null);

    public void Connect()
    {
        KeepDraft();
        if (Service is not { } service || Way is not { } way) return;
        var now = ModelPlace.Of(way.Access);
        if (now != _place) MoveTo(now);
        _isAwaited = true;
        var key = Clean(_typed) is { Length: > 0 } typed ? typed : _sent;
        if (way.Host is null) Fail(new ModelProblem(ProblemKind.BadAddress));
        else if (Encoding.UTF8.GetByteCount(key) > LongestKey) Fail(new ModelProblem(ProblemKind.BadKey));
        else if (key.Length == 0 && HasKey == false && service.NeedsKey) Fail(new ModelProblem(ProblemKind.NoKey));
        else if (!HasConsent(way)) AskAbout(way.Host);
        else Send(way.Access with { Key = key });
    }

    /// <summary>The user wants this computer to get pictures and texts.</summary>
    public void Agree()
    {
        if (AsksAboutHost is not { } host) return;
        AsksAboutHost = null;
        ModelConsent.Add(preferences, host);
        Connect();
    }

    public void Refuse()
    {
        if (AsksAboutHost is null) return;
        AsksAboutHost = null;
        Changed?.Invoke();
    }

    /// <summary>Looks whether there are new models.</summary>
    public void Refresh()
    {
        KeepDraft();
        if (!IsConnected || Way is not { } way) return;
        _isAwaited = true;
        Run(token => GetModels(way.Access, token));
    }

    /// <summary>
    /// Has the chosen model translate a word the way the user wants it. What it has refused before gets another chance with that.
    /// </summary>
    public void Test()
    {
        KeepDraft();
        if (!IsConnected || Choice.IsNone || Way is not { } way) return;
        _isAwaited = true;
        Run(async token =>
        {
            Turn(ModelPhase.Busy);
            var check = (await Ask(KeyAction.Check, way.Access, token))?.Check;
            // What it says is only true for what it was asked.
            if (Way?.Access != way.Access)
            {
                Turn(ModelPhase.Idle);
                return;
            }
            Seconds = check?.Seconds;
            if (check?.Traits is { } traits) Store(Choice with { Traits = traits });
            Finish(check);
        });
    }

    /// <summary>Takes back the consent as well.</summary>
    public void Disconnect()
    {
        if (Service is not { } service || Way is not { Host: { } host } way) return;
        (_typed, _sent, _isAwaited) = ("", "", true);
        ModelConsent.Remove(preferences, host);
        // Without a key, it is the model that makes a connection.
        if (!service.NeedsKey) Store(ModelChoice.None);
        Run(async token =>
        {
            HasKey = (await Ask(KeyAction.Forget, way.Access, token))?.IsKept ?? HasKey;
            (Models, HasAnswered, Seconds) = ([], false, null);
            Turn(HasKey == true ? ModelPhase.Undeleted : ModelPhase.Idle);
            Finished?.Invoke();
        });
    }
}
