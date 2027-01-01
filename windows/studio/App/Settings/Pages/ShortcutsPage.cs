using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Finding;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

internal sealed partial class ShortcutsPage : SettingsPage
{
    private readonly List<(HotKeySlot Slot, KeyField Field, SettingCard Card)> _keys = [];
    private readonly SettingCard _printScreen;
    private readonly Button _restore;

    public ShortcutsPage(Desk desk)
        : base(desk)
    {
        _printScreen = Card("studio.shortcuts.replace", "\uF406", Binder.Switch(Key.ReplaceSystemKeys), "studio.shortcuts.replace.note");

        Section("studio.shortcuts.title");
        foreach (var slot in HotKeySlots.All)
        {
            var field = new KeyField(desk.Recorder, desk.Preferences, slot);
            _keys.Add((slot, field, Card(slot.Title(), Glyph(slot), field)));
        }

        var help = Words(T("studio.shortcuts.help"), "NoteStyle");
        help.VerticalAlignment = VerticalAlignment.Center;
        _restore = TextButton(T("studio.shortcuts.restore"), () =>
        {
            desk.Recorder.Stop();
            HotKeySlots.Restore(desk.Preferences);
        });
        var footer = new CardPanel { Margin = new Thickness(1, 8, 0, 0) };
        footer.Children.Add(new Border());
        footer.Children.Add(help);
        footer.Children.Add(_restore);
        Add(footer);

        var overview = Group("studio.keys.title", "\uEDA7");
        overview.Expander.Margin = new Thickness(0, 24, 0, 0);
        overview.Add(Overview());

        Binder.Follow(Show, [.. HotKeySlots.All.Select(slot => slot.Setting()), Key.ReplaceSystemKeys]);
        desk.Recorder.Changed += Show;
        desk.TakenChanged += Show;
    }

    internal override void Leave()
    {
        base.Leave();
        Desk.Recorder.Changed -= Show;
        Desk.TakenChanged -= Show;
        Desk.Recorder.Stop();
    }

    private static string Glyph(HotKeySlot slot) => slot switch
    {
        HotKeySlot.Capture => "\uF407",
        HotKeySlot.Window => "\uF7ED",
        HotKeySlot.Screen => "\uE7F4",
        HotKeySlot.Repeat => "\uE8EE",
        HotKeySlot.Text => "\uE8D2",
        HotKeySlot.Translate => "\uE8C1",
        HotKeySlot.Record => "\uE714",
        HotKeySlot.Replay => "\uE81C",
        _ => "\uE916",
    };

    private void Show()
    {
        var conflicts = KeyConflicts.Of(Preferences);
        foreach (var (slot, field, card) in _keys)
        {
            field.Show();
            Caution(card, Problem(slot, conflicts));
        }
        Caution(_printScreen, Desk.IsTaken(Key.ReplaceSystemKeys) ? T("studio.shortcuts.replace.taken") : "");
        _restore.IsEnabled = !HotKeySlots.AreStandard(Preferences);
    }

    /// <summary>What is wrong with a hot key right now, or nothing.</summary>
    private string Problem(HotKeySlot slot, KeyConflicts conflicts)
    {
        if (Desk.Recorder.Slot == slot) return Desk.Recorder.Refusal.Text() is { } refusal ? T(refusal) : "";
        if (conflicts.Other(slot) is { } other) return Texts.Of("studio.shortcuts.duplicate", T(other));
        return Desk.IsTaken(slot.Setting()) ? T("studio.shortcuts.taken") : "";
    }

    private static void Caution(SettingCard card, string text)
    {
        if (card.Caution == text) return;
        card.Caution = text;
        if (text.Length > 0) Speaker.Say(card, text);
    }

    // What the keys do while an area is being selected

    private static StackPanel Overview() => Column(
        8,
        Words(T("studio.keys.before"), "StrongStyle"), Table(SelectionKeys.Before),
        Words(T("studio.keys.after"), "StrongStyle"), Table(SelectionKeys.After));

    private static StackPanel Table(IEnumerable<SelectionKey> keys)
    {
        var table = Column(6);
        table.Margin = new Thickness(0, 0, 0, 12);
        foreach (var key in keys)
        {
            string[] caps = [.. key.Caps.Select(cap => Texts.Find(cap) ?? cap)];
            var names = KeyCaps.Of(caps);
            names.VerticalAlignment = VerticalAlignment.Top;
            var meaning = Words(T(key.Meaning), "ReadingStyle");
            AutomationProperties.SetAccessibilityView(names, AccessibilityView.Raw);
            // Screen readers say both at once.
            AutomationProperties.SetName(meaning, $"{KeyCaps.Spoken(caps)}: {T(key.Meaning)}");
            var row = new Grid { ColumnSpacing = 16 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(168) });
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.Children.Add(names);
            Grid.SetColumn(meaning, 1);
            row.Children.Add(meaning);
            table.Children.Add(row);
        }
        return table;
    }
}
