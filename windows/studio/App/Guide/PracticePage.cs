using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>A first screenshot, of something that is made for it.</summary>
internal sealed partial class PracticePage : GuidePage
{
    private static readonly OutputLook s_scene = new()
    {
        CornerRadius = OutputLook.SystemCornerRadius, Shadow = Looks.Shadow.System,
        Backdrop = Backdrop.Of(BackdropChoice.Dawn, null, null), Room = Room.All(56),
    };

    private readonly StylePreview _scene = new(T("studio.practice.scene")) { Height = 264 };

    public PracticePage(Desk desk)
        : base(desk, Caps(desk))
    {
        Heading = T("studio.practice.title");
        Text = T(KeysOf(desk) is null ? "studio.practice.text.button" : "studio.practice.text");
        _scene.Loaded += (_, _) => _scene.Show(s_scene, null, glides: false);
        var start = TextButton(T("studio.practice.start"), () => desk.Send(new FromStudio.Capture()));
        start.HorizontalAlignment = HorizontalAlignment.Center;
        // Enter must not skip what somebody is about to try.
        start.Loaded += (_, _) => start.Focus(FocusState.Programmatic);
        Add(Column(16, _scene, start));
    }

    /// <summary>What to press for a first screenshot, or nothing when the user has set nothing.</summary>
    internal static HotKey? KeysOf(Desk desk) => desk.Preferences.Get(Key.ReplaceSystemKeys)
        ? new HotKey(Modifiers.None, HotKey.PrintScreen)
        : desk.Preferences.Get(Key.CaptureKey);

    private static FrameworkElement Caps(Desk desk) =>
        KeysOf(desk) is { } key ? KeyCaps.Of(Input.Names(key), isLarge: true) : SignTile("\uF407");
}
