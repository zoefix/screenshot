using Microsoft.UI.Xaml;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Files;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Pages;

internal sealed partial class CapturePage : SettingsPage
{
    /// <summary>In seconds, like in the menu of the icon in the notification area.</summary>
    private static readonly int[] s_delays = [3, 5, 10];

    private readonly Window _window;
    private readonly FolderControl _folder;
    private readonly SettingCard _folderCard;

    public CapturePage(Desk desk, WindowFrame frame)
        : base(desk)
    {
        Card("studio.capture.detect", "\uEF20", Binder.Switch(Key.DetectElements), "studio.capture.detect.note");
        Card("studio.capture.excludeOwn", "\uE727", Binder.Switch(Key.ExcludeOwnWindows), "studio.capture.excludeOwn.note");
        Card("studio.capture.icons", "\uECA5", Binder.Switch(Key.HideDesktopIcons));
        Card("studio.capture.pointer", "\uE8B0", Binder.Switch(Key.ShowCursor));
        Card(
            "studio.capture.delay", "\uE916",
            Binder.Choice(Key.Delay, s_delays, count => Texts.Of("studio.capture.delay.seconds", count)));
        Card(
            "studio.capture.color", "\uEF3C",
            Binder.Choice(Key.ColorFormat, Choices.Colors.All, format => Choices.Colors.Of(format).ToUpperInvariant()),
            "studio.capture.color.note");

        Section("studio.capture.saving");
        _folder = new FolderControl(desk, frame);
        _folderCard = Card("studio.capture.folder", "\uE8B7", _folder);
        Binder.Follow(ShowFolder, Key.SaveFolder);
        // It may be on a disk that somebody has just connected.
        _window = frame.Window;
        _window.Activated += OnActivated;

        var name = new FileNameField(Preferences);
        Group("studio.capture.name", "\uE8AC").Add(name);
        Binder.Follow(name.Show, Key.FileName, Key.Format);
        Card("studio.capture.perApp", "\uE71D", Binder.Switch(Key.FolderPerApp), "studio.capture.perApp.note");
    }

    internal override void Leave()
    {
        base.Leave();
        _window.Activated -= OnActivated;
    }

    private void OnActivated(object sender, WindowActivatedEventArgs args) => ShowFolder();

    private void ShowFolder() => _folder.Show(_folderCard);
}
