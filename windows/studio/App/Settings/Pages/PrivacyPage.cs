using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Settings.Pages;

internal sealed partial class PrivacyPage : SettingsPage
{
    public PrivacyPage(Desk desk)
        : base(desk)
    {
        Card("studio.privacy.pictures", "\uE72E", note: "studio.privacy.pictures.note");
        Card("studio.privacy.nobody", "\uE8F8", note: "studio.privacy.nobody.note");
        Card("studio.privacy.network", "\uE774", note: "studio.privacy.network.note");

        Section("studio.privacy.choices");
        Card("studio.updates.automatic", "\uE823", Binder.Switch(Key.CheckForUpdates), "studio.updates.automatic.note");
    }
}
