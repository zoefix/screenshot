using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

internal sealed partial class GeneralPage : SettingsPage
{
    private static readonly int[] s_seconds = [3, 6, 10, 20, 30];

    public GeneralPage(Desk desk)
        : base(desk)
    {
        Card(
            "studio.general.language", "\uF2B7",
            Binder.Choice(Key.Language, Choices.Languages.All, language => T($"studio.language.{Choices.Languages.Of(language)}")));
        Card("studio.general.login", "\uE7E8", Binder.Switch(Key.LaunchAtLogin), "studio.general.login.note");

        Section("studio.general.thumbnail");
        Card("studio.general.thumbnail.show", "\uE8B9", Binder.Switch(Key.ShowThumbnail), "studio.general.thumbnail.note");
        var side = Card(
            "studio.general.thumbnail.side", "\uE90D",
            Binder.Choice(
                Key.ThumbnailSide, [ThumbnailSide.Left, ThumbnailSide.Right],
                choice => T($"studio.general.thumbnail.{Choices.Sides.Of(choice)}")));
        var seconds = Card(
            "studio.general.thumbnail.seconds", "\uE916",
            Binder.Choice(Key.ThumbnailSeconds, s_seconds, count => Texts.Of("studio.general.thumbnail.seconds.value", count)));
        Binder.Follow(() => side.IsEnabled = seconds.IsEnabled = Preferences.Get(Key.ShowThumbnail), Key.ShowThumbnail);
    }
}
