using Screenshot.Studio.Keyboard;
using Windows.System;

namespace Screenshot.Studio.History;

/// <summary>The keys of <see cref="HistoryActions.Keys"/>, above all captures as well as above a large one.</summary>
internal static class HistoryKeys
{
    public static HistoryAction? ActionOf(VirtualKey key, Modifiers held) => (held, key) switch
    {
        (Modifiers.None, VirtualKey.Space) => HistoryAction.Preview,
        (Modifiers.None, VirtualKey.Enter) => HistoryAction.Edit,
        (Modifiers.Control, VirtualKey.C) => HistoryAction.Copy,
        (Modifiers.None, VirtualKey.O) => HistoryAction.Read,
        (Modifiers.None, VirtualKey.T) => HistoryAction.Translate,
        (Modifiers.None, VirtualKey.P) => HistoryAction.Pin,
        (Modifiers.Control, VirtualKey.S) => HistoryAction.Save,
        (Modifiers.None, VirtualKey.Delete) => HistoryAction.Delete,
        _ => null,
    };
}
