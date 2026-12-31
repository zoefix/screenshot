using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>Keys that nobody else uses, or the one that everybody knows.</summary>
internal sealed partial class KeysPage : GuidePage
{
    private readonly ChoiceRow _choices = new() { IsColumn = true, RowSpacing = 8 };
    private readonly ContentControl _caps = new() { IsTabStop = false };
    private readonly SettingCard _change;
    private readonly KeyField _field;
    private readonly Border _problem = new() { Visibility = Visibility.Collapsed };

    public KeysPage(Desk desk)
        : base(desk, SignTile("\uE765"))
    {
        Heading = T("studio.onboarding.shortcut.title");
        Text = T("studio.onboarding.shortcut.text");

        _choices.Add(Choice(_caps, "studio.onboarding.keys.usual", "studio.onboarding.keys.usual.note"), Look("ChoiceCardStyle"), "…");
        var printScreen = KeyCaps.Of(Input.Names(new HotKey(Modifiers.None, HotKey.PrintScreen)));
        _choices.Add(
            Choice(printScreen, "studio.onboarding.keys.printScreen", "studio.onboarding.keys.printScreen.note"), Look("ChoiceCardStyle"),
            T("studio.onboarding.keys.printScreen"));
        _choices.Chosen += index =>
        {
            Desk.Recorder.Stop();
            Desk.Preferences.Set(Key.ReplaceSystemKeys, index == 1);
        };
        foreach (var button in _choices.Buttons) ToolTipService.SetToolTip(button, null);
        ((INamedControl)_choices).Introduce(Heading, "");
        Add(_choices);

        _field = new KeyField(desk.Recorder, desk.Preferences, HotKeySlot.Capture);
        _change = new SettingCard { Header = T("studio.onboarding.keys.change"), Glyph = "\uE70F", Content = _field };
        Add(_change);
        Add(_problem);

        desk.Preferences.Changed += OnChanged;
        desk.Recorder.Changed += Show;
        desk.TakenChanged += Show;
        Show();
    }

    internal override void Leave()
    {
        Desk.Preferences.Changed -= OnChanged;
        Desk.Recorder.Changed -= Show;
        Desk.TakenChanged -= Show;
        Desk.Recorder.Stop();
    }

    /// <summary>A card with keys on it, and what choosing them means.</summary>
    private static CardPanel Choice(FrameworkElement caps, string name, string note)
    {
        var words = Column(2, Words(T(name), "StrongStyle"), Words(T(note), "NoteStyle"));
        words.VerticalAlignment = VerticalAlignment.Center;
        caps.VerticalAlignment = VerticalAlignment.Center;
        var panel = new CardPanel();
        panel.Children.Add(new Border());
        panel.Children.Add(words);
        panel.Children.Add(caps);
        return panel;
    }

    private void OnChanged(string name)
    {
        if (name == Key.CaptureKey.Name || name == Key.ReplaceSystemKeys.Name) Show();
    }

    private void Show()
    {
        var replaces = Desk.Preferences.Get(Key.ReplaceSystemKeys);
        var names = Desk.Preferences.Get(Key.CaptureKey) is { } key ? Input.Names(key) : [];
        _choices.Index = replaces ? 1 : 0;
        _caps.Content = names.Count > 0 ? KeyCaps.Of(names) : Words(T("studio.shortcuts.none"), "ReadingStyle");
        var spoken = names.Count > 0 ? KeyCaps.Spoken(names) : T("studio.shortcuts.none");
        AutomationProperties.SetName(_choices.Buttons[0], $"{spoken}: {T("studio.onboarding.keys.usual")}");
        _field.Show();
        _change.Visibility = replaces ? Visibility.Collapsed : Visibility.Visible;
        _change.Caution = Desk.Recorder.Refusal.Text() is { } refusal ? T(refusal)
            : Desk.IsTaken(Key.CaptureKey) ? T("studio.shortcuts.taken")
            : "";
        ShowProblem(replaces && Desk.IsTaken(Key.ReplaceSystemKeys));
    }

    /// <summary>Windows or another program does not give the key away.</summary>
    private void ShowProblem(bool isTaken)
    {
        if (isTaken == (_problem.Visibility == Visibility.Visible)) return;
        _problem.Visibility = isTaken ? Visibility.Visible : Visibility.Collapsed;
        _problem.Child = isTaken ? Caution(T("studio.shortcuts.replace.taken")) : null;
        if (isTaken) Speaker.Say(_choices, T("studio.shortcuts.replace.taken"));
    }
}
