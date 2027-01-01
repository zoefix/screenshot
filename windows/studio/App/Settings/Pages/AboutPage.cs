using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Updating;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

internal sealed partial class AboutPage : SettingsPage
{
    private readonly ProgressRing _ring = new()
    {
        Width = 20, Height = 20, MinWidth = 0, MinHeight = 0, VerticalAlignment = VerticalAlignment.Center,
    };

    private readonly Button _check;
    private readonly Button _see;
    private readonly SettingCard _state;

    public AboutPage(Desk desk)
        : base(desk)
    {
        Add(Title(desk.About.Version));

        AutomationProperties.SetAccessibilityView(_ring, AccessibilityView.Raw);
        _check = TextButton(T("studio.updates.check"), () => desk.Send(new FromStudio.CheckForUpdates()));
        _see = TextButton(T("studio.updates.show"), desk.AskForUpdateWindow, "AccentButtonStyle");
        _state = Card("studio.updates.check", "\uE895", Row(12, _ring, _check, _see));
        Card("studio.updates.automatic", "\uE823", Binder.Switch(Key.CheckForUpdates), "studio.updates.automatic.note");

        Section("studio.about.more");
        Card("studio.about.source", "\uE943", LinkButton("GitHub", AppPlaces.Source));
        Card("studio.about.license", "\uEB95", LinkButton("MIT", AppPlaces.License));
        Card("studio.about.parts", "\uE8F1", TextButton(T("studio.about.parts.show"), () => Computer.Open(AppPlaces.Parts)));
        var copyright = Words(T("studio.about.copyright"), "NoteStyle");
        copyright.Margin = new Thickness(1, 12, 0, 0);
        Add(copyright);

        Binder.Follow(ShowUpdates, Key.LastUpdateCheck);
        desk.UpdateChanged += OnUpdateChanged;
    }

    internal override void Leave()
    {
        base.Leave();
        Desk.UpdateChanged -= OnUpdateChanged;
    }

    private static StackPanel Title(string version)
    {
        var number = Words(Texts.Of("studio.about.version", version), "ReadingStyle");
        number.IsTextSelectionEnabled = true;
        var words = Column(2, Words("Screenshot", "SubtitleStyle"), number);
        words.VerticalAlignment = VerticalAlignment.Center;
        var row = Row(20, Emblem(72), words);
        row.Margin = new Thickness(0, 4, 0, 20);
        return row;
    }

    private void OnUpdateChanged()
    {
        var before = _state.Header;
        ShowUpdates();
        // Not every step of a download, only what it is about.
        if (Desk.Update is not UpdateState.Loading && _state.Header != before) Speaker.Say(_state, _state.Header);
    }

    private void ShowUpdates()
    {
        var state = Desk.Update;
        var isBusy = UpdateWords.IsBusy(state);
        _state.Header = UpdateWords.Headline(state, Desk.About.Version);
        _state.Description = UpdateWords.Explanation(state) ?? UpdateWords.LastCheck(Preferences);
        (_state.Glyph, _state.Style) = state switch
        {
            UpdateState.Current => ("\uE930", Look("GoodCardStyle")),
            UpdateState.Available or UpdateState.Loading or UpdateState.Installing => ("\uE896", Look("NewsCardStyle")),
            UpdateState.Failed => ("\uE7BA", Look("CautionCardStyle")),
            _ => ("\uE895", Look("CardStyle")),
        };
        _ring.Visibility = isBusy ? Visibility.Visible : Visibility.Collapsed;
        _ring.IsActive = isBusy;
        // There is more to see as soon as it is about a certain version.
        _see.Visibility = state.About is null ? Visibility.Collapsed : Visibility.Visible;
        _check.Visibility = state.About is null ? Visibility.Visible : Visibility.Collapsed;
        _check.IsEnabled = !isBusy;
    }
}
