using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Messages;

/// <summary>What the program that stays open can do with captures of the history.</summary>
public enum CaptureAction
{
    /// <summary>The finished image goes to the clipboard.</summary>
    Copy,

    /// <summary>It goes to the folder for screenshots.</summary>
    Save,

    /// <summary>It goes in front of everything.</summary>
    Pin,

    /// <summary>What is written in them goes to the clipboard.</summary>
    Text,

    /// <summary>It opens with its texts in another language. Only for a single one.</summary>
    Translate,

    /// <summary>Files for dragging and for a close look, which the answer names.</summary>
    Export,

    /// <summary>A new capture with all of them next to each other.</summary>
    CombineAcross,

    /// <summary>The same, one below the other.</summary>
    CombineDown,
}

public static class CaptureActions
{
    /// <summary>The names in the messages.</summary>
    public static Names<CaptureAction> Names { get; } = new(
        (CaptureAction.Copy, "copy"), (CaptureAction.Save, "save"), (CaptureAction.Pin, "pin"), (CaptureAction.Text, "text"),
        (CaptureAction.Translate, "translate"), (CaptureAction.Export, "export"), (CaptureAction.CombineAcross, "combine-across"),
        (CaptureAction.CombineDown, "combine-down"));
}
