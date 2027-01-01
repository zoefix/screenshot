using Screenshot.Studio.History;
using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Pictures;

/// <summary>The text in a large capture: lit up, and with a part of it selected.</summary>
internal static class ReadingShots
{
    public static IReadOnlyList<Shot> All { get; } =
    [
        Of("lit", _ => { }),
        Of("selected", history =>
        {
            history.Status.Hide();
            history.Viewer.Text.Select(SampleReader.Part.From, SampleReader.Part.To);
        }),
    ];

    /// <param name="then">What happens after the key that lights it up.</param>
    private static Shot Of(string name, Action<HistoryWindow> then) => new($"history-text-{name}", WindowKind.History, Arrange)
    {
        Coverage = Coverage.Colors,
        Then = subject =>
        {
            // Everything that it waits for is there already.
            _ = subject.History.Viewer.Read();
            then(subject.History);
        },
    };

    private static void Arrange(Subject subject)
    {
        var history = subject.History;
        history.Model.Selection.Only(SampleCaptures.Marked);
        if (history.Model.Find(SampleCaptures.Marked) is { } entry) history.View(entry);
    }
}
