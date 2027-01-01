using System.Text.Json;
using static Screenshot.Studio.Translation.ModelJson;

namespace Screenshot.Studio.Translation;

/// <summary>What stays as it is about everybody who translates. The core knows it, and nobody writes it down here.</summary>
public sealed record TranslationFacts(
    IReadOnlyList<ServiceFacts> Services, IReadOnlyList<LanguageFacts> Languages, IReadOnlyList<AssistantFacts> Assistants)
{
    /// <summary>Those that run on this computer, or all others.</summary>
    public IReadOnlyList<ServiceFacts> ServicesAt(bool isLocal) => [.. Services.Where(service => service.IsLocal == isLocal)];

    /// <summary>The service that is chosen, or the first one of its kind.</summary>
    public ServiceFacts Service(string id, bool isLocal)
    {
        var services = ServicesAt(isLocal);
        return services.FirstOrDefault(service => service.Id == id) ?? services[0];
    }

    public AssistantFacts Assistant(string id) => Assistants.FirstOrDefault(assistant => assistant.Id == id) ?? Assistants[0];

    internal static TranslationFacts Read(JsonElement facts) => new(
        [.. facts.GetProperty("services").EnumerateArray().Select(ServiceFacts.Read)],
        [
            .. facts.GetProperty("languages").EnumerateArray()
                .Select(language => new LanguageFacts(Word(language, "tag"), Word(language, "name"))),
        ],
        [
            .. facts.GetProperty("assistants").EnumerateArray().Select(assistant => new AssistantFacts(
                Word(assistant, "id"), Word(assistant, "name"), Word(assistant, "company"), Word(assistant, "consent"))),
        ]);
}

/// <param name="Name">The same in every language. Null for the one whose address comes from the user.</param>
/// <param name="IsLocal">A program on this computer.</param>
/// <param name="NeedsKey">Nobody gets an answer without a key.</param>
/// <param name="UsualRegion">Where the user most likely has an account.</param>
/// <param name="Sites">In the order to offer them. More than one only if keys of one do not work in another.</param>
public sealed record ServiceFacts(
    string Id, string? Name, bool IsLocal, bool NeedsKey, string UsualRegion, IReadOnlyList<SiteFacts> Sites)
{
    /// <summary>Anthropic has done away with the temperature.</summary>
    public bool HasTemperature => Id != "anthropic";

    /// <param name="region">What the user has chosen, if anything.</param>
    public SiteFacts Site(string? region) => Find(region) ?? Find(UsualRegion) ?? Sites[0];

    internal static ServiceFacts Read(JsonElement service) => new(
        Word(service, "id"), Part(service, "name")?.GetString(), service.GetProperty("isLocal").GetBoolean(),
        service.GetProperty("needsKey").GetBoolean(), Word(service, "usualRegion"),
        [.. service.GetProperty("sites").EnumerateArray().Select(SiteFacts.Read)]);

    private SiteFacts? Find(string? region) => Sites.FirstOrDefault(site => site.Region == region);
}

/// <summary>Where a service is run.</summary>
/// <param name="KeyPage">Where people get a key. Empty if nobody needs one.</param>
/// <param name="Protocols">The usual one first.</param>
public sealed record SiteFacts(string Region, string KeyPage, IReadOnlyList<ProtocolFacts> Protocols)
{
    /// <summary>The address that everybody uses who has no other one. Empty for the service whose address comes from the user.</summary>
    public string Endpoint(string protocol) => (Protocols.FirstOrDefault(one => one.Protocol == protocol) ?? Protocols[0]).Endpoint;

    internal static SiteFacts Read(JsonElement site) => new(
        Word(site, "region"), Word(site, "keyPage"),
        [
            .. site.GetProperty("protocols").EnumerateArray()
                .Select(line => new ProtocolFacts(Word(line, "protocol"), Word(line, "endpoint"))),
        ]);
}

public sealed record ProtocolFacts(string Protocol, string Endpoint);

/// <param name="Tag">BCP 47.</param>
/// <param name="Name">In the language itself.</param>
public sealed record LanguageFacts(string Tag, string Name);

/// <param name="Name">The same in every language, like the company that gets the texts.</param>
/// <param name="Consent">How the settings remember that the user has agreed. No computer has a name like this.</param>
public sealed record AssistantFacts(string Id, string Name, string Company, string Consent);
