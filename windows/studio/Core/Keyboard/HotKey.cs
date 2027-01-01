using System.Globalization;
using System.Text;

namespace Screenshot.Studio.Keyboard;

/// <summary>The values of <c>RegisterHotKey</c>.</summary>
[Flags]
public enum Modifiers
{
    None = 0,
    Alt = 1,
    Control = 2,
    Shift = 4,
    Windows = 8,
}

/// <summary>A key with modifiers. Written as <c>ctrl+shift+49</c>, with the number that Windows has for the key.</summary>
public readonly record struct HotKey(Modifiers Modifiers, ushort Key)
{
    /// <summary>What to send when there is to be no hot key: a mouse button, which counts as none (windows/settings/src/keys.rs).</summary>
    public const string None = "1";

    public const ushort PrintScreen = 0x2C;

    private const ushort F1 = 0x70;
    private const ushort F24 = 0x87;

    private static readonly (Modifiers Modifier, string Name)[] s_names =
    [
        (Modifiers.Control, "ctrl"), (Modifiers.Alt, "alt"), (Modifiers.Shift, "shift"), (Modifiers.Windows, "win"),
    ];

    /// <summary>
    /// Function keys and Print Screen work alone. Everything else needs more than Shift, or it would swallow normal typing.
    /// </summary>
    public bool IsUsable => Key is PrintScreen or >= F1 and <= F24
        || (Modifiers & (Modifiers.Control | Modifiers.Alt | Modifiers.Windows)) != 0;

    public static bool TryParse(string? text, out HotKey key)
    {
        key = default;
        if (string.IsNullOrEmpty(text)) return false;
        var modifiers = Modifiers.None;
        var end = text.LastIndexOf('+');
        foreach (var name in end < 0 ? [] : text[..end].Split('+', StringSplitOptions.RemoveEmptyEntries))
        {
            var known = Array.Find(s_names, one => one.Name == name).Modifier;
            if (known == Modifiers.None) return false;
            modifiers |= known;
        }
        if (!ushort.TryParse(text.AsSpan(end + 1), NumberStyles.None, CultureInfo.InvariantCulture, out var number)) return false;
        if (number is 0 or >= 255) return false;
        key = new HotKey(modifiers, number);
        return true;
    }

    public override string ToString()
    {
        var text = new StringBuilder();
        foreach (var (modifier, name) in s_names)
        {
            if (Modifiers.HasFlag(modifier)) text.Append(name).Append('+');
        }
        return text.Append(Key.ToString(CultureInfo.InvariantCulture)).ToString();
    }
}
