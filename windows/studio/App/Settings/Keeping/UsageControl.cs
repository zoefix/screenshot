using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Keeping;

/// <summary>What the history holds, with the ways to look at it and to get rid of it.</summary>
internal sealed partial class UsageControl : Compound, INamedControl
{
    private readonly Desk _desk;
    private readonly Button _show;
    private readonly Button _delete;
    private SettingCard? _card;

    /// <summary>Only the last of several measurements counts.</summary>
    private int _measured;

    public UsageControl(Desk desk)
    {
        _desk = desk;
        _show = TextButton(T("history.pane.show"), () => desk.AskFor(WindowKind.History));
        _delete = TextButton(T("history.pane.deleteAll"), DeleteAll);
        _delete.IsEnabled = false;
        var row = new FlowPanel();
        row.Children.Add(_show);
        row.Children.Add(_delete);
        Content = row;
    }

    void INamedControl.Introduce(string name, string description)
    {
        AutomationProperties.SetHelpText(_show, description);
        AutomationProperties.SetHelpText(_delete, description);
    }

    /// <summary>From now on this card says how much there is.</summary>
    public void Connect(SettingCard card)
    {
        _card = card;
        // It takes a moment, and then nothing below it should move.
        card.Description = " ";
        Measure();
    }

    public async void Measure()
    {
        using var busy = PictureLoader.Expect();
        var number = ++_measured;
        try
        {
            var store = _desk.Captures;
            var (count, bytes) = await Task.Run(() => (store.Entries().Count(entry => !entry.IsTemporary), store.Size()));
            if (number != _measured) return;
            _delete.IsEnabled = count > 0;
            _card!.Description = count == 0 ? HistoryHeader.HowMany(0) : $"{HistoryHeader.HowMany(count)} · {Moments.Size(bytes)}";
        }
        // Then nobody knows, and the card says nothing about it.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }

    private async void DeleteAll()
    {
        var note = Words(T("history.pane.deleteAll.note"));
        if (!await Dialogs.Ask(this, T("history.pane.deleteAll.title"), note, T("history.delete"), isHarmless: false)) return;
        _delete.IsEnabled = false;
        try
        {
            var store = _desk.Captures;
            string[] ids = [.. await Task.Run(() => store.Entries().Select(entry => entry.Id))];
            // Nobody can go on drawing on something that is not there any more.
            _desk.TellOfDeleted(ids);
            if (await Task.Run(store.RemoveAll)) Speaker.Say(this, Texts.Of("access.history.deleted", ids.Length));
            else await Dialogs.Tell(this, T("history.failed.delete"), T("history.failed.delete.note"));
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            await Dialogs.Tell(this, T("history.failed.delete"), T("history.failed.delete.note"));
        }
        Measure();
    }
}
