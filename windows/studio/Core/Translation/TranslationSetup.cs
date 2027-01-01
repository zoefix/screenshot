using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Translation;

/// <summary>
/// Everything that it takes to set up who translates. It stays while the user goes from one page of the settings to another, so that nobody
/// has to connect anything twice.
/// </summary>
public sealed class TranslationSetup
{
    /// <summary>The other program knows about keys at once.</summary>
    private static readonly TimeSpan s_moment = TimeSpan.FromSeconds(10);

    /// <summary>A little longer than the other program gives the assistants.</summary>
    private static readonly TimeSpan s_while = TimeSpan.FromSeconds(40);

    private readonly KeyDesk _keys;
    private readonly AssistantDesk _assistants;

    /// <param name="country">The code of the user's, such as <c>TW</c>.</param>
    public TranslationSetup(PreferenceModel preferences, Action<FromStudio> send, string country)
    {
        (_keys, _assistants) = (new KeyDesk(send, s_moment), new AssistantDesk(send, s_while));
        Guide = new TranslationGuide(country);
        Models = new ModelSetup(preferences, Guide, _keys);
        Assistants = new AssistantSetup(preferences, Guide, _assistants.Look);
    }

    public TranslationGuide Guide { get; }

    public ModelSetup Models { get; }

    public AssistantSetup Assistants { get; }

    public void Take(ToStudio.ModelKey answer) => _keys.Take(answer);

    public void Take(ToStudio.Assistants answer) => _assistants.Take(answer);
}
