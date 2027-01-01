using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Keeping;

/// <summary>
/// How long captures stay, and how much room they may take up. A choice that would delete some of them at once counts only after the user
/// has agreed.
/// </summary>
internal sealed class LimitLists
{
    private readonly Desk _desk;
    private readonly ChoiceList<int> _days = new(NameOfDays);
    private readonly ChoiceList<int> _gigabytes = new(NameOfSize);

    public LimitLists(Desk desk, Binder binder)
    {
        _desk = desk;
        _days.Chosen += days => Propose(Chosen with { Days = days });
        _gigabytes.Chosen += size => Propose(Chosen with { Gigabytes = size });
        binder.Follow(Show, Key.HistoryDays, Key.HistoryGigabytes);
    }

    /// <summary>Captures are gone because of a new limit.</summary>
    public event Action? Cleaned;

    public ComboBox Days => _days.Control;

    public ComboBox Gigabytes => _gigabytes.Control;

    private HistoryLimits Chosen => new(_desk.Preferences.Get(Key.HistoryDays), _desk.Preferences.Get(Key.HistoryGigabytes));

    private static string NameOfDays(int days) => days switch
    {
        0 => T("history.pane.days.forever"),
        365 => T("history.pane.days.year"),
        _ => Texts.Of("history.pane.days.value", days),
    };

    private static string NameOfSize(int gigabytes) =>
        gigabytes == 0 ? T("history.pane.size.none") : Texts.Of("history.pane.size.value", gigabytes);

    private void Show()
    {
        var chosen = Chosen;
        _days.Show(HistoryLimits.Offered(HistoryLimits.OfferedDays, chosen.Days), chosen.Days);
        _gigabytes.Show(HistoryLimits.Offered(HistoryLimits.OfferedGigabytes, chosen.Gigabytes), chosen.Gigabytes);
    }

    private async void Propose(HistoryLimits limits)
    {
        try
        {
            var store = _desk.Captures;
            var count = limits.IsStricterThan(Chosen) ? await Task.Run(() => store.CountOutdated(limits.Days, limits.Gigabytes)) : 0;
            if (count > 0 && !await Ask(count)) return;
            _desk.Preferences.Set(Key.HistoryDays, limits.Days);
            _desk.Preferences.Set(Key.HistoryGigabytes, limits.Gigabytes);
            if (count == 0) return;
            await Task.Run(() => store.Clean(limits.Days, limits.Gigabytes));
            Cleaned?.Invoke();
        }
        // Nobody knows what would be deleted, so the limit stays the one that it was.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        finally
        {
            Show();
        }
    }

    private Task<bool> Ask(int count)
    {
        var title = count == 1 ? T("history.pane.limit.one") : Texts.Of("history.pane.limit", count);
        return Dialogs.Ask(_days.Control, title, Words(T("history.pane.limit.note")), T("history.delete"), isHarmless: false);
    }
}
