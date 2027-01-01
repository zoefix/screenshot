using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Keyboard;

/// <summary>Keys that more than one function of the app would answer to.</summary>
public sealed class KeyConflicts(IReadOnlyDictionary<HotKeySlot, HotKey?> keys, bool replacesSystem)
{
    private static readonly HotKey s_printScreen = new(Modifiers.None, HotKey.PrintScreen);

    public static KeyConflicts Of(PreferenceModel preferences) => new(
        HotKeySlots.All.ToDictionary(slot => slot, slot => preferences.Get(slot.Setting())), preferences.Get(Key.ReplaceSystemKeys));

    /// <summary>The key of the text that names who else answers to the keys of this one. Null for nobody.</summary>
    public string? Other(HotKeySlot slot)
    {
        if (keys.GetValueOrDefault(slot) is not { } key) return null;
        if (replacesSystem && key == s_printScreen) return "studio.shortcuts.replace";
        return HotKeySlots.All
            .Where(other => other != slot && keys.GetValueOrDefault(other) == key).Select(HotKeySlots.Title).FirstOrDefault();
    }
}
