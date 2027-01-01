using Screenshot.Studio.Messages;

namespace Screenshot.Studio.History;

/// <summary>What can be done with the captures that are selected, in the order of the menu.</summary>
public enum HistoryAction
{
    Preview,
    Edit,
    Copy,
    Read,
    Translate,
    Pin,
    Save,
    Reveal,
    Stack,
    Line,
    Delete,
}

public static class HistoryActions
{
    /// <summary>More at once would take long, open too many windows or fill the clipboard.</summary>
    public const int MostTogether = 20;

    public static IReadOnlyList<HistoryAction> All { get; } = Enum.GetValues<HistoryAction>();

    /// <summary>The key of the text that names it.</summary>
    public static string Title(this HistoryAction action) => action switch
    {
        HistoryAction.Preview => "history.preview",
        HistoryAction.Edit => "studio.menu.edit",
        HistoryAction.Copy => "action.copy",
        HistoryAction.Read => "history.read",
        HistoryAction.Translate => "selection.translate",
        HistoryAction.Pin => "selection.pin",
        HistoryAction.Save => "action.save",
        HistoryAction.Reveal => "thumbnail.reveal",
        HistoryAction.Stack => "history.combine.down",
        HistoryAction.Line => "history.combine.across",
        HistoryAction.Delete => "history.delete",
        _ => throw new ArgumentOutOfRangeException(nameof(action), action, null),
    };

    /// <summary>The keys that do the same, if there are any. One that has a name in every language is the key of a text.</summary>
    public static IReadOnlyList<string> Keys(this HistoryAction action) => action switch
    {
        HistoryAction.Preview => ["key.space"],
        HistoryAction.Edit => ["Enter"],
        HistoryAction.Copy => ["Ctrl", "C"],
        HistoryAction.Read => ["O"],
        HistoryAction.Translate => ["T"],
        HistoryAction.Pin => ["P"],
        HistoryAction.Save => ["Ctrl", "S"],
        HistoryAction.Delete => ["Delete"],
        _ => [],
    };

    /// <summary>Whether it can be done with so many captures.</summary>
    public static bool Takes(this HistoryAction action, int count) => action switch
    {
        HistoryAction.Save or HistoryAction.Reveal or HistoryAction.Delete or HistoryAction.Preview => count >= 1,
        HistoryAction.Stack or HistoryAction.Line => count is >= 2 and <= MostTogether,
        // There is one translation on the screen at a time.
        HistoryAction.Translate => count == 1,
        _ => count is >= 1 and <= MostTogether,
    };

    /// <summary>What the other program does for it. Null for what happens here.</summary>
    public static CaptureAction? Job(this HistoryAction action) => action switch
    {
        HistoryAction.Copy => CaptureAction.Copy,
        HistoryAction.Read => CaptureAction.Text,
        HistoryAction.Translate => CaptureAction.Translate,
        HistoryAction.Pin => CaptureAction.Pin,
        HistoryAction.Save => CaptureAction.Save,
        HistoryAction.Stack => CaptureAction.CombineDown,
        HistoryAction.Line => CaptureAction.CombineAcross,
        _ => null,
    };
}

/// <summary>What to tell the user when something did not work.</summary>
/// <param name="Title">The key of a text, like the other one.</param>
/// <param name="Note">What to do about it. Takes the name of the folder for screenshots, or nothing.</param>
public sealed record HistoryFailure(string Title, string Note)
{
    public static HistoryFailure Deleting { get; } = new("history.failed.delete", "history.failed.delete.note");

    /// <param name="problem">What the other program has said.</param>
    public static HistoryFailure Of(string problem) => problem switch
    {
        "history.failed.large" => new(problem, "history.failed.large.note"),
        "history.gone" => new(problem, "history.preview.failed.note"),
        "open.failed" => new("history.failed.drop", problem),
        "history.open.failed" => new("history.failed.drop", problem),
        "error.save.space" or "error.save.permission" or "error.save.other" or "error.save.format" =>
            new("editor.save.failed", "editor.save.failed.note"),
        _ => new("editor.save.failed", "history.failed.image.note"),
    };

    /// <summary>Nothing is wrong with the image, there is only nothing to read in it. That needs no more than a few words.</summary>
    public static bool IsMinor(string problem) => problem is "read.nothing" or "read.failed";
}
