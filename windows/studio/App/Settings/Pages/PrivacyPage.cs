using Microsoft.UI.Xaml;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Keeping;
using Screenshot.Studio.Shell;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

/// <summary>What happens to captures, which of them stay on this computer and for how long, and what the app does by itself.</summary>
internal sealed partial class PrivacyPage : SettingsPage
{
    private readonly WindowFrame _frame;
    private readonly ProgramRows _programs;
    private readonly UsageControl _usage;

    public PrivacyPage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        _frame = frame;
        Card("studio.privacy.pictures", "\uE72E", note: "studio.privacy.pictures.note");
        Card("studio.privacy.nobody", "\uE8F8", note: "studio.privacy.nobody.note");
        Card("studio.privacy.network", "\uE774", note: "studio.privacy.network.note");
        new ConsentRows(desk).Connect(Group("studio.privacy.models", "\uE8C1", note: "studio.privacy.models.note", opens: true), Binder);

        Section("studio.pane.history");
        Card("history.pane.keep", "\uE81C", Binder.Switch(Key.KeepsHistory), "history.pane.keep.note");
        var limits = new LimitLists(desk, Binder);
        Card("history.pane.days", "\uE787", limits.Days);
        Card("history.pane.size", "\uEDA2", limits.Gigabytes);
        var redacted = Words(T("history.pane.redacted"), "NoteStyle");
        redacted.Margin = new Thickness(1, 6, 0, 12);
        Add(redacted);

        var text = Card("history.pane.text", "\uE8D2", Binder.Switch(Key.HistoryReadsText), "history.pane.text.note");
        // Nobody can find anything where nothing is kept.
        Binder.Follow(() => text.IsEnabled = Preferences.Get(Key.KeepsHistory), Key.KeepsHistory);
        _programs = new ProgramRows(desk, frame, Key.HistoryExcludedApps, "history.pane.excluded.message");
        _programs.Connect(Group("history.pane.excluded", "\uE71D", _programs.Button, "history.pane.excluded.note"), Binder);

        _usage = new UsageControl(desk);
        _usage.Connect(Card("history.pane.used", "\uE8B9", _usage));
        limits.Cleaned += _usage.Measure;
        Card("history.pane.asks", "\uE897", Binder.Switch(Key.HistoryAsks));

        Section("studio.privacy.choices");
        Card("studio.updates.automatic", "\uE823", Binder.Switch(Key.CheckForUpdates), "studio.updates.automatic.note");

        _programs.Look();
        frame.Window.Activated += OnActivated;
    }

    internal override void Leave()
    {
        base.Leave();
        _frame.Window.Activated -= OnActivated;
    }

    /// <summary>Whoever comes back may have captured something in the meantime, or opened a program to leave it out.</summary>
    private void OnActivated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated) return;
        _programs.Look();
        _usage.Measure();
    }
}
