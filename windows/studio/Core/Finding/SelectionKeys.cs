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
        new(["key.arrows"], "hint.move"),
        new(["C"], "hint.color"),
        new(["M"], "keys.ruler"),
        new(["O"], "selection.read"),
        new(["T"], "selection.translate"),
        new(["R"], "selection.record"),
        new(["Enter"], "hint.screen"),
        new(["Esc"], "action.cancel"),
    ];

    public static IReadOnlyList<SelectionKey> After { get; } =
    [
        new(["Enter"], "hint.accept"),
        new(["S"], "action.save"),
        new(["O"], "selection.read"),
        new(["T"], "selection.translate"),
        new(["P"], "selection.pin"),
        new(["L"], "selection.scroll"),
        new(["R"], "selection.record"),
        new(["E"], "selection.edit"),
        new(["F"], "action.style"),
        new(["1", "…", "0"], "keys.tools"),
        new(["key.space"], "access.mark.place"),
        new(["Tab"], "access.walk"),
        new(["I"], "marks.pickColor"),
        new(["Ctrl", "Z"], "action.undo"),
        new(["Shift", "key.drag"], "keys.add"),
        new(["D"], "hint.size"),
        new(["key.arrows"], "hint.move"),
        new(["Ctrl", "key.arrows"], "hint.resize"),
        new(["Esc"], "action.cancel"),
    ];

    public static IEnumerable<SelectionKey> All => Before.Concat(After);
}
