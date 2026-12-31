using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Keyboard;

/// <summary>What a hot key can stand for, in the order of the settings.</summary>
public enum HotKeySlot
{
    Capture,
    Window,
    Screen,
    Repeat,
    Delayed,
}

public static class HotKeySlots
{
    public static IReadOnlyList<HotKeySlot> All { get; } =
        [HotKeySlot.Capture, HotKeySlot.Window, HotKeySlot.Screen, HotKeySlot.Repeat, HotKeySlot.Delayed];

    public static Setting<HotKey?> Setting(this HotKeySlot slot) => slot switch
    {
        HotKeySlot.Capture => Key.CaptureKey,
        HotKeySlot.Window => Key.WindowKey,
        HotKeySlot.Screen => Key.ScreenKey,
        HotKeySlot.Repeat => Key.RepeatKey,
        HotKeySlot.Delayed => Key.DelayedKey,
        _ => throw new ArgumentOutOfRangeException(nameof(slot), slot, null),
    };

    /// <summary>The key of the text that names it.</summary>
    public static string Title(this HotKeySlot slot) => slot switch
    {
        HotKeySlot.Capture => "studio.shortcut.capture",
        HotKeySlot.Window => "studio.shortcut.window",
        HotKeySlot.Screen => "studio.shortcut.screen",
        HotKeySlot.Repeat => "studio.shortcut.repeat",
        HotKeySlot.Delayed => "studio.shortcut.delayed",
        _ => throw new ArgumentOutOfRangeException(nameof(slot), slot, null),
    };

    /// <summary>Whether all of them are as the app came.</summary>
    public static bool AreStandard(PreferenceModel preferences) => All.All(slot => preferences.IsStandard(slot.Setting()));

    public static void Restore(PreferenceModel preferences)
    {
        foreach (var slot in All) preferences.Reset(slot.Setting());
    }
}
