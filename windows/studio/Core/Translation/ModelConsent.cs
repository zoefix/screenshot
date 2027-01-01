using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>
/// The computers and assistants that the user has allowed to get pictures and texts, as the setting stores them: one on each line. A
/// changed address is another computer, and needs a new permission (windows/translation/src/consent.rs).
/// </summary>
public sealed class ModelConsent
{
    private readonly List<string> _hosts;

    private ModelConsent(string text) => _hosts = [.. text.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries)];

    /// <summary>In the order in which the user has agreed.</summary>
    public IReadOnlyList<string> Hosts => _hosts;

    public static ModelConsent Of(PreferenceModel preferences) => new(preferences.Get(TranslationKey.Consent));

    public static void Add(PreferenceModel preferences, string host)
    {
        var consent = Of(preferences);
        if (host.Length == 0 || consent.Includes(host)) return;
        consent._hosts.Add(host.ToLowerInvariant());
        consent.StoreIn(preferences);
    }

    public static void Remove(PreferenceModel preferences, string host)
    {
        var consent = Of(preferences);
        consent._hosts.RemoveAll(other => IsSame(other, host));
        consent.StoreIn(preferences);
    }

    public bool Includes(string host) => _hosts.Exists(other => IsSame(other, host));

    private static bool IsSame(string one, string other) => one.Equals(other, StringComparison.OrdinalIgnoreCase);

    private void StoreIn(PreferenceModel preferences) => preferences.Set(TranslationKey.Consent, string.Join('\n', _hosts));
}
