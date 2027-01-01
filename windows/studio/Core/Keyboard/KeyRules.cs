namespace Screenshot.Studio.Keyboard;

/// <summary>Why keys cannot be a hot key.</summary>
public enum Refusal
{
    None,

    /// <summary>They would swallow normal typing.</summary>
    Typing,

    /// <summary>Windows needs them itself.</summary>
    System,

    /// <summary>Every other program needs them, such as Ctrl+C.</summary>
    Editing,

    /// <summary>There is a switch for this key, because Windows has to give it away first.</summary>
    PrintScreen,
}

public static class KeyRules
{
    private const ushort Tab = 0x09;
    private const ushort Escape = 0x1B;
    private const ushort Space = 0x20;
    private const ushort Delete = 0x2E;
    private const ushort F4 = 0x73;
    private const ushort F12 = 0x7B;
    private const Modifiers ControlShift = Modifiers.Control | Modifiers.Shift;
    private const Modifiers ControlAlt = Modifiers.Control | Modifiers.Alt;

    public static Refusal Check(HotKey key) => key switch
    {
        { Modifiers: Modifiers.None, Key: HotKey.PrintScreen } => Refusal.PrintScreen,
        // Reserved for debuggers.
        { Modifiers: Modifiers.None, Key: F12 } => Refusal.System,
        { IsUsable: false } => Refusal.Typing,
        { Key: Tab or Escape or Space or F4 } when key.Modifiers.HasFlag(Modifiers.Alt) => Refusal.System,
        { Modifiers: Modifiers.Control or ControlShift, Key: Escape } => Refusal.System,
        { Modifiers: ControlAlt, Key: Delete } => Refusal.System,
        { Modifiers: Modifiers.Windows, Key: 'L' } => Refusal.System,
        { Modifiers: Modifiers.Control, Key: 'A' or 'C' or 'V' or 'X' or 'Z' } => Refusal.Editing,
        _ => Refusal.None,
    };

    /// <summary>The key of the text that explains it.</summary>
    public static string? Text(this Refusal refusal) => refusal switch
    {
        Refusal.Typing => "studio.shortcuts.refused",
        Refusal.System => "studio.shortcuts.refused.system",
        Refusal.Editing => "studio.shortcuts.refused.editing",
        Refusal.PrintScreen => "studio.shortcuts.refused.printScreen",
        _ => null,
    };
}
