using Screenshot.Studio.Keyboard;

namespace Screenshot.Studio.Editor;

/// <summary>What the keys and the buttons of the editor do.</summary>
public enum EditorAction
{
    Undo,
    Redo,
    Delete,
    Duplicate,
    Move,
    Resize,
    WalkOn,
    WalkBack,
    Place,

    /// <summary>One step back: out of whatever somebody is doing.</summary>
    Leave,

    /// <summary>What is being cropped stays so.</summary>
    Accept,
    Tool,
    PickColor,
    Crop,
    Rotate,
    Flip,
    Fit,
    Actual,
    ZoomIn,
    ZoomOut,
    Copy,
    Save,
    Share,
    Pin,

    /// <summary>The text of the image lights up and is copied, or the image gets its light back.</summary>
    Read,

    /// <summary>The image opens with its texts in another language.</summary>
    Translate,

    /// <summary>The look of the image shows at the side, or goes again.</summary>
    ShowLook,
}

/// <summary>What has the keyboard.</summary>
public enum KeyboardPlace
{
    Canvas,
    Tools,

    /// <summary>Lists and sliders, which need most keys for themselves.</summary>
    Look,

    /// <summary>Any field for letters, wherever it is.</summary>
    Text,
}

/// <param name="Dx">In pixels of the image, like the other one.</param>
/// <param name="Tool">One of <see cref="MarkTools.All"/>, for the action of this name.</param>
public readonly record struct EditorCommand(EditorAction Action, double Dx = 0, double Dy = 0, string? Tool = null);

/// <summary>The same keys as in the selection, and those that every program for Windows has.</summary>
public static class EditorKeys
{
    private const Modifiers ControlShift = Modifiers.Control | Modifiers.Shift;

    /// <param name="key">The number that Windows has for it.</param>
    public static EditorCommand? Find(ushort key, Modifiers held, KeyboardPlace place) => (place, Anywhere(key, held)) switch
    {
        (KeyboardPlace.Canvas, { } command) => command,
        (KeyboardPlace.Canvas, null) => OnCanvas(key, held),
        (KeyboardPlace.Tools, var command) => command,
        (KeyboardPlace.Look, { } command) when held != Modifiers.None => command,
        // Everything else belongs to the text.
        (KeyboardPlace.Text, { } command) when command.Action
            is EditorAction.Save or EditorAction.Fit or EditorAction.Actual or EditorAction.ZoomIn or EditorAction.ZoomOut => command,
        _ => null,
    };

    /// <summary>Whether it happens again and again for as long as somebody holds the key down.</summary>
    public static bool Repeats(EditorAction action) => action
        is EditorAction.Undo or EditorAction.Redo or EditorAction.Delete or EditorAction.Move or EditorAction.Resize
        or EditorAction.WalkOn or EditorAction.WalkBack or EditorAction.ZoomIn or EditorAction.ZoomOut;

    private static EditorCommand? Anywhere(ushort key, Modifiers held) => (held, key) switch
    {
        (Modifiers.Control, 'Z') => new(EditorAction.Undo),
        (Modifiers.Control, 'Y') or (ControlShift, 'Z') => new(EditorAction.Redo),
        (Modifiers.Control, 'D') => new(EditorAction.Duplicate),
        (Modifiers.Control, 'K') => new(EditorAction.Crop),
        (Modifiers.Control, 'R') => new(EditorAction.Rotate),
        (Modifiers.Control, 'C') => new(EditorAction.Copy),
        (Modifiers.Control, 'S') => new(EditorAction.Save),
        (Modifiers.Control, '0' or NumPad0) => new(EditorAction.Fit),
        (Modifiers.Control, '1' or NumPad1) => new(EditorAction.Actual),
        // On some keyboards the plus sign needs the Shift key.
        (Modifiers.Control or ControlShift, Plus or NumPadPlus) => new(EditorAction.ZoomIn),
        (Modifiers.Control, Minus or NumPadMinus) => new(EditorAction.ZoomOut),
        (Modifiers.None, Delete or Backspace) => new(EditorAction.Delete),
        (Modifiers.None, Escape) => new(EditorAction.Leave),
        (Modifiers.None, 'I') => new(EditorAction.PickColor),
        (Modifiers.None, 'P') => new(EditorAction.Pin),
        (Modifiers.None, 'O') => new(EditorAction.Read),
        (Modifiers.None, 'T') => new(EditorAction.Translate),
        (Modifiers.None, >= '0' and <= '9') => new(EditorAction.Tool, Tool: MarkTools.For((char)key)),
        (Modifiers.None, >= NumPad0 and <= NumPad0 + 9) => new(EditorAction.Tool, Tool: MarkTools.For((char)('0' + key - NumPad0))),
        _ => null,
    };

    /// <summary>Buttons need these for themselves.</summary>
    private static EditorCommand? OnCanvas(ushort key, Modifiers held) => (held, key) switch
    {
        (Modifiers.None, Space) => new(EditorAction.Place),
        (Modifiers.None, Enter) => new(EditorAction.Accept),
        (Modifiers.None, Tab) => new(EditorAction.WalkOn),
        (Modifiers.Shift, Tab) => new(EditorAction.WalkBack),
        (Modifiers.None, >= Left and <= Down) => Towards(EditorAction.Move, key, 1),
        (Modifiers.Shift, >= Left and <= Down) => Towards(EditorAction.Move, key, 10),
        (Modifiers.Control, >= Left and <= Down) => Towards(EditorAction.Resize, key, 1),
        (ControlShift, >= Left and <= Down) => Towards(EditorAction.Resize, key, 10),
        _ => null,
    };

    /// <summary>What is on the keys, for the tip of a button. Null where there is none.</summary>
    public static string? Caption(EditorAction action) => action switch
    {
        EditorAction.Undo => "Ctrl+Z",
        EditorAction.Redo => "Ctrl+Y",
        EditorAction.PickColor => "I",
        EditorAction.Crop => "Ctrl+K",
        EditorAction.Rotate => "Ctrl+R",
        EditorAction.Fit => "Ctrl+0",
        EditorAction.Actual => "Ctrl+1",
        EditorAction.ZoomIn => "Ctrl++",
        EditorAction.ZoomOut => "Ctrl+-",
        EditorAction.Copy => "Ctrl+C",
        EditorAction.Save => "Ctrl+S",
        EditorAction.Pin => "P",
        EditorAction.Read => "O",
        EditorAction.Translate => "T",
        EditorAction.Accept => "Enter",
        EditorAction.Leave => "Esc",
        _ => null,
    };

    private static EditorCommand Towards(EditorAction action, ushort key, double step) => key switch
    {
        Left => new(action, Dx: -step),
        Right => new(action, Dx: step),
        Up => new(action, Dy: -step),
        _ => new(action, Dy: step),
    };

    private const ushort Backspace = 0x08;
    private const ushort Tab = 0x09;
    private const ushort Enter = 0x0D;
    private const ushort Escape = 0x1B;
    private const ushort Space = 0x20;
    private const ushort Left = 0x25;
    private const ushort Up = 0x26;
    private const ushort Right = 0x27;
    private const ushort Down = 0x28;
    private const ushort Delete = 0x2E;
    private const ushort NumPad0 = 0x60;
    private const ushort NumPad1 = 0x61;
    private const ushort NumPadPlus = 0x6B;
    private const ushort NumPadMinus = 0x6D;
    private const ushort Plus = 0xBB;
    private const ushort Minus = 0xBD;
}
