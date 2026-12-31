namespace Screenshot.Studio.Finding;

/// <summary>A key that works while an area is being selected, for the overview in the settings.</summary>
/// <param name="Caps">What is on the keys, or the key of a text for those that have a name.</param>
/// <param name="Meaning">The key of the text that explains it.</param>
public sealed record SelectionKey(IReadOnlyList<string> Caps, string Meaning);

/// <summary>The same as in windows/screenshot/src/overlay/hints.rs, with the same texts.</summary>
public static class SelectionKeys
{
    public static IReadOnlyList<SelectionKey> Before { get; } =
    [
        new(["key.drag"], "hint.drag"),
        new(["key.click"], "hint.window"),
        new(["Tab"], "hint.level"),
        new(["Shift"], "hint.square"),
        new(["Alt"], "hint.center"),
        new(["key.space"], "hint.space"),
        new(["C"], "hint.color"),
        new(["Enter"], "hint.screen"),
        new(["Esc"], "action.cancel"),
    ];

    public static IReadOnlyList<SelectionKey> After { get; } =
    [
        new(["Enter"], "hint.accept"),
        new(["S"], "action.save"),
        new(["F"], "action.style"),
        new(["D"], "hint.size"),
        new(["key.arrows"], "hint.move"),
        new(["Ctrl", "key.arrows"], "hint.resize"),
        new(["Esc"], "action.cancel"),
    ];

    public static IEnumerable<SelectionKey> All => Before.Concat(After);
}
