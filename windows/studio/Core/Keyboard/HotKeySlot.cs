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

    /// <summary>What is written in an area goes to the clipboard.</summary>
    Text,

    /// <summary>What is written in an area appears in another language, right where it is.</summary>
    Translate,
    Record,

    /// <summary>The last seconds become a movie.</summary>
    Replay,
}

public static class HotKeySlots
{
    public static IReadOnlyList<HotKeySlot> All { get; } =
    [
        HotKeySlot.Capture, HotKeySlot.Window, HotKeySlot.Screen, HotKeySlot.Repeat, HotKeySlot.Delayed, HotKeySlot.Text,
        HotKeySlot.Translate, HotKeySlot.Record, HotKeySlot.Replay,
    ];

    public static Setting<HotKey?> Setting(this HotKeySlot slot) => slot switch
    {
        HotKeySlot.Capture => Key.CaptureKey,
        HotKeySlot.Window => Key.WindowKey,
        HotKeySlot.Screen => Key.ScreenKey,
        HotKeySlot.Repeat => Key.RepeatKey,
        HotKeySlot.Delayed => Key.DelayedKey,
        HotKeySlot.Text => Key.TextKey,
        HotKeySlot.Translate => Key.TranslateKey,
        HotKeySlot.Record => Key.RecordKey,
        HotKeySlot.Replay => Key.ReplayKey,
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
        HotKeySlot.Text => "studio.shortcut.text",
        HotKeySlot.Translate => "studio.shortcut.translate",
        HotKeySlot.Record => "studio.shortcut.record",
        HotKeySlot.Replay => "studio.shortcut.replay",
        _ => throw new ArgumentOutOfRangeException(nameof(slot), slot, null),
    };

    /// <summary>Whether all of them are as the app came.</summary>
    public static bool AreStandard(PreferenceModel preferences) => All.All(slot => preferences.IsStandard(slot.Setting()));

    public static void Restore(PreferenceModel preferences)
    {
        foreach (var slot in All) preferences.Reset(slot.Setting());
    }
}
