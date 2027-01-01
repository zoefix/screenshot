using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>Where to find everything from now on.</summary>
internal sealed partial class DonePage : GuidePage
{
    private readonly Binder _binder;

    /// <param name="hasPractised">There is a first screenshot on the clipboard.</param>
    public DonePage(Desk desk, bool hasPractised)
        : base(desk, Seal())
    {
        Heading = T("studio.done.title");
        Text = hasPractised ? T("studio.done.practised")
            : PracticePage.KeysOf(desk) is { } key ? Texts.Of("studio.done.shortcut", KeyCaps.Spoken(Input.Names(key)))
            : T("studio.done.menu");
        _binder = new Binder(desk.Preferences);
        Add(Column(
            4,
            new SettingCard { Header = T("studio.done.place"), Description = T("studio.done.place.note"), Glyph = "\uE946" },
            new SettingCard
            {
                Header = T("studio.general.login"), Description = T("studio.general.login.note"), Glyph = "\uE7E8",
                Content = _binder.Switch(Key.LaunchAtLogin),
            }));
    }

    internal override void Leave() => _binder.Dispose();

    private static FontIcon Seal()
    {
        var seal = Sign(StatusSign.Good);
        seal.FontSize = 64;
        return seal;
    }
}
