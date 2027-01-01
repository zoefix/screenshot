using Screenshot.Studio.Keyboard;

namespace Screenshot.Studio.Movies;

public enum MovieAction
{
    /// <summary>Or pause.</summary>
    Play,

    /// <summary>One picture back.</summary>
    StepBack,
    StepOn,

    /// <summary>The part to keep begins where the playhead is.</summary>
    SetStart,
    SetEnd,
    Crop,

    /// <summary>As a new file.</summary>
    Save,
    Replace,

    /// <summary>What the movie becomes shows at the side, or goes again.</summary>
    ShowPane,

    /// <summary>One step back: out of whatever somebody is doing.</summary>
    Leave,
}

/// <summary>The keys that people know from every program to cut movies.</summary>
public static class MovieKeys
{
    private const ushort Escape = 0x1B;
    private const ushort Space = 0x20;
    private const ushort Left = 0x25;
    private const ushort Right = 0x27;

    /// <param name="key">The number that Windows has for it.</param>
    /// <param name="isInPane">The keyboard is in a list, a slider or a field, which need most keys for themselves.</param>
    public static MovieAction? Find(ushort key, Modifiers held, bool isInPane) => (held, key) switch
    {
        (Modifiers.Control, 'K') => MovieAction.Crop,
        (Modifiers.Control, 'S') => MovieAction.Save,
        (Modifiers.None, Escape) => MovieAction.Leave,
        _ when isInPane => null,
        (Modifiers.None, Space) => MovieAction.Play,
        (Modifiers.None, Left) => MovieAction.StepBack,
        (Modifiers.None, Right) => MovieAction.StepOn,
        (Modifiers.None, 'I') => MovieAction.SetStart,
        (Modifiers.None, 'O') => MovieAction.SetEnd,
        _ => null,
    };

    /// <summary>Whether it happens again and again for as long as somebody holds the key down.</summary>
    public static bool Repeats(MovieAction action) => action is MovieAction.StepBack or MovieAction.StepOn;

    /// <summary>What is on the keys, for the tip of a button. Null where there is none.</summary>
    public static string? Caption(MovieAction action) => action switch
    {
        MovieAction.Play => "Space",
        MovieAction.SetStart => "I",
        MovieAction.SetEnd => "O",
        MovieAction.Crop => "Ctrl+K",
        MovieAction.Save => "Ctrl+S",
        _ => null,
    };
}
