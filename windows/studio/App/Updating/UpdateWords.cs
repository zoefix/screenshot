using Screenshot.Studio.Messages;
using Screenshot.Studio.Notes;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Updating;

/// <summary>The state of updates in words.</summary>
internal static class UpdateWords
{
    private const int LongestVersion = 32;

    /// <param name="version">Of this program.</param>
    public static string Headline(UpdateState state, string version) => state switch
    {
        UpdateState.Checking => T("studio.updates.checking"),
        UpdateState.Current => T("studio.updates.latest"),
        UpdateState.Available { News: var news } => Offer(news),
        UpdateState.Loading { Share: var share } => Downloading(share),
        UpdateState.Installing => T("studio.updates.installing"),
        UpdateState.Failed { About: null } => T("studio.updates.checkFailed"),
        UpdateState.Failed => T("studio.updates.installFailed"),
        _ => Texts.Of("studio.updates.current", version),
    };

    public static string Offer(News news) => Texts.Of("studio.updates.offer", Untrusted.Line(news.Version, LongestVersion));

    public static string Downloading(double share) => Texts.Of("studio.updates.downloading", (int)(share * 100));

    /// <summary>What went wrong, what it means and what to do. Null when nothing did.</summary>
    public static string? Explanation(UpdateState state) => state is UpdateState.Failed failed ? Desk.Explain(failed.Problem) : null;

    public static string LastCheck(PreferenceModel preferences)
    {
        var seconds = preferences.Get(Key.LastUpdateCheck);
        // It may be anything, because it comes from a file.
        if (seconds is not (> 0 and < 1e11)) return T("studio.updates.never");
        var moment = DateTimeOffset.FromUnixTimeSeconds((long)seconds);
        return Texts.Of("studio.updates.lastCheck", Moments.Time(moment, Texts.Language));
    }

    public static bool IsBusy(UpdateState state) => state is UpdateState.Checking or UpdateState.Loading or UpdateState.Installing;
}
