namespace Screenshot.Studio.Keyboard;

/// <summary>What is written on the keys.</summary>
public static class KeyNames
{
    private static readonly (Modifiers Modifier, string Name)[] s_modifiers =
    [
        (Modifiers.Control, "Ctrl"), (Modifiers.Alt, "Alt"), (Modifiers.Shift, "Shift"), (Modifiers.Windows, "Win"),
    ];

    /// <summary>Keys that are called the same whatever the keyboard.</summary>
    private static readonly Dictionary<ushort, string> s_names = new()
    {
        [0x03] = "Break", [0x08] = "Backspace", [0x09] = "Tab", [0x0C] = "Clear", [0x0D] = "Enter", [0x13] = "Pause",
        [0x14] = "Caps Lock", [0x1B] = "Esc", [0x20] = "Space", [0x21] = "Page Up", [0x22] = "Page Down", [0x23] = "End",
        [0x24] = "Home", [0x25] = "←", [0x26] = "↑", [0x27] = "→", [0x28] = "↓", [HotKey.PrintScreen] = "PrtScn",
        [0x2D] = "Insert", [0x2E] = "Delete", [0x5D] = "Menu", [0x6A] = "Num *", [0x6B] = "Num +", [0x6D] = "Num -",
        [0x6E] = "Num .", [0x6F] = "Num /", [0x90] = "Num Lock", [0x91] = "Scroll Lock",
    };

    /// <summary>For the keys that differ from one keyboard to the next, <paramref name="letter"/> tells what they type.</summary>
    public static string Of(ushort key, Func<ushort, char?> letter) => key switch
    {
        _ when s_names.TryGetValue(key, out var name) => name,
        // Letters and digits. On some keyboards the digits need Shift, but everybody still calls them by the digit.
        >= 0x30 and <= 0x39 or >= 0x41 and <= 0x5A => ((char)key).ToString(),
        >= 0x60 and <= 0x69 => $"Num {key - 0x60}",
        >= 0x70 and <= 0x87 => $"F{key - 0x6F}",
        _ => letter(key) is { } typed ? char.ToUpperInvariant(typed).ToString() : $"#{key}",
    };

    /// <summary>In the order in which Windows writes them.</summary>
    public static IReadOnlyList<string> Of(Modifiers modifiers) =>
        [.. s_modifiers.Where(one => modifiers.HasFlag(one.Modifier)).Select(one => one.Name)];

    /// <summary>One name for each key that has to be pressed.</summary>
    public static IReadOnlyList<string> Of(HotKey key, Func<ushort, char?> letter) => [.. Of(key.Modifiers), Of(key.Key, letter)];
}
