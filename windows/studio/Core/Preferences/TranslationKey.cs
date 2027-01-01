using static Screenshot.Studio.Preferences.SettingKinds;

namespace Screenshot.Studio.Preferences;

/// <summary>The settings about translations. Names, standards and limits are those of windows/settings/src/keys.rs.</summary>
public static class TranslationKey
{
    /// <summary>The services that have settings of their own, as the core calls them.</summary>
    public static IReadOnlyList<string> Services { get; } =
    [
        "openai", "anthropic", "gemini", "deepseek", "kimi", "qwen", "glm", "minimax", "grok", "mistral", "openrouter", "custom",
        "ollama", "lmstudio",
    ];

    /// <summary>The same for the programs on this computer that translate with the plan of the user.</summary>
    public static IReadOnlyList<string> Assistants { get; } = ["codex", "agy", "dsh", "qwen"];

    /// <summary>BCP 47, like the next one. Empty for the language of the app.</summary>
    public static Setting<string> Target { get; } = Text("translate.target", "");

    /// <summary>For text that is in the first one already. Empty for one that suits that.</summary>
    public static Setting<string> Second { get; } = Text("translate.second", "");
    public static Setting<TranslationEngine> Engine { get; } = Choice("translate.engine", Choices.Engines);

    /// <summary>How a translation begins to be shown. Chosen where it is on the screen.</summary>
    public static Setting<TranslationView> View { get; } = Choice("translate.view", Choices.TranslationViews);
    public static Setting<string> CloudService { get; } = Known("translate.cloud", "openai", Services);

    /// <summary>The one that runs on this computer.</summary>
    public static Setting<string> LocalService { get; } = Known("translate.local", "ollama", Services);
    public static Setting<string> Assistant { get; } = Known("translate.assistant", "codex", Assistants);

    /// <summary>For <c>ModelConsent</c>: a computer or an assistant on each line.</summary>
    public static Setting<string> Consent { get; } = Text("translate.consent", "");

    /// <summary>JSON in a text, for <c>Glossary</c>.</summary>
    public static Setting<string> Glossary { get; } = Text("translate.glossary", "[]");

    /// <summary>For <c>ExcludedPrograms</c>: the programs whose captures never leave this computer.</summary>
    public static Setting<string> ExcludedApps { get; } = Text("translate.excludedApps", "");

    private static readonly Dictionary<string, ServiceSettings> s_services =
        Services.ToDictionary(id => id, id => new ServiceSettings(id));
    private static readonly Dictionary<string, AssistantSettings> s_assistants =
        Assistants.ToDictionary(id => id, id => new AssistantSettings(id));

    /// <summary>Those that there are only once.</summary>
    internal static IReadOnlyList<Setting> Single { get; } =
        [Target, Second, Engine, View, CloudService, LocalService, Assistant, Consent, Glossary, ExcludedApps];

    /// <summary>Those that there are once for each service, and then those for each assistant.</summary>
    internal static IReadOnlyList<Setting> Families { get; } =
    [
        .. Services.SelectMany(id => s_services[id].All),
        .. Assistants.SelectMany(id => s_assistants[id].All),
    ];

    /// <param name="id">One of <see cref="Services"/>.</param>
    public static ServiceSettings OfService(string id) => s_services[id];

    /// <param name="id">One of <see cref="Assistants"/>.</param>
    public static AssistantSettings OfAssistant(string id) => s_assistants[id];

    /// <summary>The same setting of every service, for whoever follows all of them.</summary>
    public static IEnumerable<Setting> OfAllServices(Func<ServiceSettings, Setting> setting) =>
        Services.Select(id => setting(s_services[id]));
}

/// <summary>What there is to set about a service, such as <c>translate.openai.model</c>. Nothing leaves that to the app.</summary>
public sealed class ServiceSettings
{
    internal ServiceSettings(string service)
    {
        Region = MaybeText(Name("region"));
        Protocol = MaybeText(Name("protocol"));
        Endpoint = Text(Name("endpoint"), "");
        Model = Text(Name("model"), "");
        Effort = MaybeText(Name("effort"));
        Temperature = MaybeNumber(Name("temperature"), 0, 2);
        Limit = MaybeWhole(Name("limit"), 1_000, 1_000_000);
        SeesPicture = Flag(Name("picture"), true);
        Extras = Text(Name("extras"), "");
        All = [Region, Protocol, Endpoint, Model, Effort, Temperature, Limit, SeesPicture, Extras];

        string Name(string field) => string.Join('.', "translate", service, field);
    }

    /// <summary>Where the user has an account.</summary>
    public Setting<string?> Region { get; }

    /// <summary>The language in which the service is spoken to.</summary>
    public Setting<string?> Protocol { get; }

    /// <summary>Another address than the usual one, such as that of a proxy.</summary>
    public Setting<string> Endpoint { get; }

    /// <summary>For <c>ModelChoice</c>: JSON in a text, with what is known about the model.</summary>
    public Setting<string> Model { get; }

    /// <summary>How long the model thinks.</summary>
    public Setting<string?> Effort { get; }
    public Setting<double?> Temperature { get; }

    /// <summary>The longest answer in tokens, thoughts included.</summary>
    public Setting<int?> Limit { get; }

    /// <summary>The model gets the picture as well as the text.</summary>
    public Setting<bool> SeesPicture { get; }

    /// <summary>More fields for every request, as a JSON object.</summary>
    public Setting<string> Extras { get; }

    public IReadOnlyList<Setting> All { get; }
}

/// <summary>What an assistant thinks with. Empty texts leave it to the assistant.</summary>
public sealed class AssistantSettings
{
    internal AssistantSettings(string assistant)
    {
        Model = Text(Name("model"), "");
        Effort = Text(Name("effort"), "");
        All = [Model, Effort];

        string Name(string field) => string.Join('.', "translate", "assistant", assistant, field);
    }

    public Setting<string> Model { get; }

    /// <summary>How hard the model thinks.</summary>
    public Setting<string> Effort { get; }

    public IReadOnlyList<Setting> All { get; }
}
