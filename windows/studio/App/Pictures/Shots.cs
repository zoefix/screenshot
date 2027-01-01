using Screenshot.Studio.Guide;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Settings.Pages;

namespace Screenshot.Studio.Pictures;

/// <summary>Every page of the settings, every step of the guide, and every state of an update and of the windows to work in.</summary>
internal static class Shots
{
    private static readonly News s_news = new(
        "1.2.0", "Screenshot 1.2", SampleNotes.Text, "https://github.com/zoefix/screenshot/releases/tag/v1.2.0",
        new DateTimeOffset(2026, 12, 31, 8, 0, 0, TimeSpan.Zero), 61_000_000);

    public static IReadOnlyList<Shot> All { get; } =
    [
        Page("general", Pane.General),
        Page("shortcuts", Pane.Shortcuts, subject => subject.Desk.Receive(new ToStudio.TakenKeys([Key.WindowKey.Name]))),
        Page("shortcuts-recording", Pane.Shortcuts, subject =>
        {
            subject.Desk.Recorder.Start(HotKeySlot.Screen);
            subject.Desk.Recorder.Press(new HotKey(Modifiers.Shift, 'S'));
        }),
        Page("shortcuts-open", Pane.Shortcuts, Expand),
        Page("capture", Pane.Capture) with { Changes = [(Key.SaveFolder, @"E:\Pictures\Screenshots")] },
        Page("capture-open", Pane.Capture, Expand),
        Page("style-transparent", Pane.Style) with { Changes = [(Key.Format, "jpeg")] },
        Page("style-backdrop", Pane.Style, Expand) with
        {
            Changes = [(Key.Style, "backdrop"), (Key.Ratio, "3:2"), (Key.Watermark, "github.com/zoefix"), (Key.Format, "avif")],
        },
        Page("style-solid", Pane.Style) with
        {
            Changes = [(Key.Style, "backdrop"), (Key.Backdrop, "solid"), (Key.BackdropPadding, 16.0), (Key.Watermark, "Screenshot")],
        },
        Page("style-picture", Pane.Style) with
        {
            Changes = [(Key.Style, "backdrop"), (Key.Backdrop, "picture"), (Key.FollowSystemCorners, false)],
        },
        Page("style-plain", Pane.Style) with { Changes = [(Key.Style, "plain")] },
        Page("style-presets", Pane.Style, subject => ((StylePage)subject.Settings.Page!).Presets.Open()) with
        {
            Changes = [(Key.Presets, SamplePresets)], IsCovered = true,
        },
        Page("style-naming", Pane.Style, subject =>
        {
            // There is nothing to lay a question on before the page is in the window.
            subject.Settings.Page!.UpdateLayout();
            ((StylePage)subject.Settings.Page).Presets.Keep();
        }) with { IsCovered = true },
        Page("recording", Pane.Recording) with { Changes = [(Key.RecordsMicrophone, true)] },
        Page("recording-open", Pane.Recording, Expand) with
        {
            Changes = [(Key.RecordsMicrophone, true), (Key.Microphone, "{2}"), (Key.ShowsCamera, true), (Key.Replay, true)],
        },
        Page("recording-animation", Pane.Recording) with
        {
            Changes = [(Key.RecordFormat, "gif"), (Key.ShownKeys, "shortcuts")], Coverage = Coverage.Languages,
        },
        Page("recording-refused", Pane.Recording) with
        {
            Changes = [(Key.RecordsMicrophone, true), (Key.ShowsCamera, true), (Key.ShownKeys, "all")], Fate = MovieFate.Refused,
            Coverage = Coverage.Languages,
        },
        .. TranslationShots.All,
        Page("privacy", Pane.Privacy),
        // One that is there on most computers, and one that is not there any more.
        Page("privacy-open", Pane.Privacy, Expand) with
        {
            Changes =
            [
                (Key.HistoryExcludedApps, "msedge.exe\nkeepass.exe"), (Key.HistoryDays, 90.0),
                (TranslationKey.Consent, "api.example.com\nassistant/codex"),
            ],
        },
        Page("privacy-off", Pane.Privacy) with { Changes = [(Key.KeepsHistory, false)] },
        Page("about", Pane.About),
        Page("about-available", Pane.About, subject => Tell(subject, new UpdateState.Available(s_news))),
        Page("about-checking", Pane.About, subject => Tell(subject, new UpdateState.Checking())) with { IsRestless = true },
        Page("about-failed", Pane.About, subject => Tell(subject, new UpdateState.Failed(null, "update.failed.download"))),
        Page("search", Pane.General, subject => subject.Settings.ShowResults("shift")) with { IsCovered = true },
        Page("search-nothing", Pane.General, subject => subject.Settings.ShowResults("xyz")) with { IsCovered = true },
        Page("problem", Pane.General, subject => subject.Desk.Receive(new ToStudio.Problem("backdrop.failed"))),

        Step("welcome", GuideStep.Welcome),
        Step("keys", GuideStep.Keys),
        Step("keys-taken", GuideStep.Keys, [(Key.ReplaceSystemKeys, true)]),
        Step("practice", GuideStep.Practice),
        Step("practice-prtscn", GuideStep.Practice, [(Key.ReplaceSystemKeys, true)]),
        Step("done", GuideStep.Done),
        new("guide-practised", WindowKind.Guide, subject =>
        {
            subject.Guide.Go(GuideStep.Practice);
            subject.Desk.Receive(new ToStudio.Tried());
        }),

        State("unknown", new UpdateState.Unknown()),
        State("checking", new UpdateState.Checking()) with { IsRestless = true },
        State("current", new UpdateState.Current()),
        State("available", new UpdateState.Available(s_news)),
        State("loading", new UpdateState.Loading(s_news, 0.42)),
        State("installing", new UpdateState.Installing(s_news)) with { IsRestless = true },
        State("failed", new UpdateState.Failed(s_news, "update.failed.checksum")),
        State("check-failed", new UpdateState.Failed(null, "update.failed.server")),

        .. HistoryShots.All,
        .. ReadingShots.All,
        .. EditorShots.All,
        .. MovieShots.All,
    ];

    /// <summary>Two looks that somebody could have kept, the way the other program stores them.</summary>
    private const string SamplePresets = """
        [{"name":"Blog","style":"backdrop","settings":{"followsSystemCorners":true,"cornerRadius":16,"shadow":"system","shadowRoom":28,
        "backdrop":"dusk","padding":56,"ratio":"16:9","watermark":""}},{"name":"Chat","style":"transparent","settings":{
        "followsSystemCorners":true,"cornerRadius":16,"shadow":"system","shadowRoom":28,"backdrop":"dawn","padding":56,"ratio":"free",
        "watermark":""}}]
        """;

    private static Shot Page(string name, Pane pane, Action<Subject>? then = null) =>
        new($"settings-{name}", WindowKind.Settings, subject =>
        {
            subject.Settings.Turn(pane);
            then?.Invoke(subject);
        });

    private static Shot Step(string name, GuideStep step, IReadOnlyList<(Setting Setting, object? Value)>? changes = null) =>
        new($"guide-{name}", WindowKind.Guide, subject =>
        {
            if (changes is not null) subject.Desk.Receive(new ToStudio.TakenKeys([Key.ReplaceSystemKeys.Name]));
            // From the beginning, because the last page depends on what somebody has done before.
            subject.Guide.Go(GuideStep.Welcome);
            subject.Guide.Go(step);
        })
        {
            Changes = changes ?? [],
        };

    private static Shot State(string name, UpdateState state) => new($"update-{name}", WindowKind.Update, subject => Tell(subject, state));

    private static void Expand(Subject subject) => subject.Settings.Page!.ExpandAll();

    private static void Tell(Subject subject, UpdateState state) => subject.Desk.Receive(new ToStudio.Update(state));
}
