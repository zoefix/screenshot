using Screenshot.Studio.History;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Windows.Foundation;

namespace Screenshot.Studio.Pictures;

/// <summary>Every state of the window with the captures.</summary>
internal static class HistoryShots
{
    public static IReadOnlyList<Shot> All { get; } =
    [
        Of("all"),
        Of("selected", history =>
        {
            foreach (var place in new[] { 1, 3, 4 }) history.Model.Selection.Press(place, adds: true, extends: false);
        }) with { Coverage = Coverage.Sizes },
        Of("filtered", history => history.Seek(new HistoryFilter("", "Microsoft Edge"))) with { Coverage = Coverage.Sizes },
        // It is written in the pictures and nowhere else.
        Of("found", history => history.Seek(new HistoryFilter("started", null))) with { Coverage = Coverage.Colors },
        Of("nothing", history => history.Seek(new HistoryFilter("xyz", null))) with { Changes = [(Key.HistoryReadsText, true)] },
        Of("nothing-text", history => history.Seek(new HistoryFilter("xyz", null))),
        Of("menu", history =>
        {
            history.Model.Selection.Only(SampleCaptures.Marked);
            history.Model.Selection.Press(1, adds: true, extends: false);
            history.OpenMenu(history.Frame.Root, new Point(240, 220));
        }) with { IsCovered = true },
        Of("question", history =>
        {
            history.Model.Selection.Only(SampleCaptures.Marked);
            history.Perform(HistoryAction.Delete);
        }) with { IsCovered = true },
        Of("failure", history => history.Complain(HistoryFailure.Deleting)),
        Of("saving", history =>
        {
            history.Status.Work(3, 12, () => { });
            history.Status.Hurry();
        }) with { Coverage = Coverage.Colors },
        Of("saved", history => history.Status.Tell(
            Texts.Of("history.saved", 12, "Screenshots"), "\uE73E", [@"C:\Users\you\Pictures\Screenshots\Screenshot.png"])),
        Of("drop", history => history.ShowTarget()) with { Coverage = Coverage.Languages },

        Of("large", history => View(history, SampleCaptures.Marked)),
        Of("large-closer", history => View(history, SampleCaptures.Marked)) with
        {
            Coverage = Coverage.Colors, Then = subject => subject.History.Viewer.ZoomTo(2.5),
        },
        Of("large-long", history => View(history, SampleCaptures.Long)) with { Coverage = Coverage.Colors },

        Of("empty") with { HasNoCaptures = true },
        Of("off") with { HasNoCaptures = true, Changes = [(Key.KeepsHistory, false)] },
    ];

    private static Shot Of(string name, Action<HistoryWindow>? arrange = null) =>
        new($"history-{name}", WindowKind.History, subject => arrange?.Invoke(subject.History));

    private static void View(HistoryWindow history, string id)
    {
        history.Model.Selection.Only(id);
        if (history.Model.Find(id) is { } entry) history.View(entry);
    }
}
