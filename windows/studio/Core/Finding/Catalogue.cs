using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.Finding;

/// <summary>Something that a page of the settings shows.</summary>
/// <param name="Name">The key of its name, which its card has as well.</param>
public sealed record Entry(Pane Pane, string Name)
{
    /// <summary>What it changes.</summary>
    public IReadOnlyList<Setting> Settings { get; init; } = [];

    /// <summary>The keys of the texts around it.</summary>
    public IReadOnlyList<string> Texts { get; init; } = [];

    /// <summary>What is the same in every language.</summary>
    public IReadOnlyList<string> Words { get; init; } = [];

    /// <summary>It is there only while images have one of these styles.</summary>
    public IReadOnlyList<OutputStyle>? Styles { get; init; }

    /// <summary>It is there only while one of these translates.</summary>
    public IReadOnlyList<TranslationEngine>? Engines { get; init; }
}

/// <summary>Everything that the settings show, page by page.</summary>
public static class Catalogue
{
    private static readonly OutputStyle[] s_shaped = [OutputStyle.Transparent, OutputStyle.Backdrop];
    private static readonly OutputStyle[] s_backdrop = [OutputStyle.Backdrop];

    /// <summary>A model with an address of its own.</summary>
    private static readonly TranslationEngine[] s_modelled = [TranslationEngine.Cloud, TranslationEngine.Local];
    private static readonly TranslationEngine[] s_assisted = [TranslationEngine.Assistant];
    private static readonly TranslationEngine[] s_thinking = [.. s_modelled, .. s_assisted];

    /// <summary>Somebody else gets to see captures.</summary>
    private static readonly TranslationEngine[] s_sending = [TranslationEngine.Cloud, TranslationEngine.Assistant];

    public static IReadOnlyList<Entry> All { get; } =
    [
        new(Pane.General, "studio.general.language")
        {
            Settings = [Key.Language], Texts = ["studio.language.system"], Words = ["English", "日本語", "中文", "Language"],
        },
        new(Pane.General, "studio.general.login") { Settings = [Key.LaunchAtLogin], Texts = ["studio.general.login.note"] },
        new(Pane.General, "studio.general.thumbnail.show")
        {
            Settings = [Key.ShowThumbnail], Texts = ["studio.general.thumbnail", "studio.general.thumbnail.note"],
        },
        new(Pane.General, "studio.general.thumbnail.side")
        {
            Settings = [Key.ThumbnailSide],
            Texts = ["studio.general.thumbnail", "studio.general.thumbnail.left", "studio.general.thumbnail.right"],
        },
        new(Pane.General, "studio.general.thumbnail.seconds") { Settings = [Key.ThumbnailSeconds], Texts = ["studio.general.thumbnail"] },

        .. HotKeySlots.All.Select(slot => new Entry(Pane.Shortcuts, slot.Title())
        {
            Settings = [slot.Setting()], Texts = ["studio.pane.shortcuts"], Words = ["Ctrl", "Shift", "Alt", "Win"],
        }),
        new(Pane.Shortcuts, "studio.shortcuts.replace")
        {
            Settings = [Key.ReplaceSystemKeys], Texts = ["studio.shortcuts.replace.note"],
            Words = ["Print Screen", "PrtSc", "Snipping Tool"],
        },
        new(Pane.Shortcuts, "studio.keys.title")
        {
            Texts = [.. SelectionKeys.All.Select(key => key.Meaning)], Words = ["Enter", "Esc", "Tab", "Shift", "Alt", "Ctrl"],
        },

        new(Pane.Capture, "studio.capture.detect") { Settings = [Key.DetectElements], Texts = ["studio.capture.detect.note"] },
        new(Pane.Capture, "studio.capture.excludeOwn") { Settings = [Key.ExcludeOwnWindows], Texts = ["studio.capture.excludeOwn.note"] },
        new(Pane.Capture, "studio.capture.icons") { Settings = [Key.HideDesktopIcons] },
        new(Pane.Capture, "studio.capture.pointer") { Settings = [Key.ShowCursor] },
        new(Pane.Capture, "studio.capture.delay") { Settings = [Key.Delay] },
        new(Pane.Capture, "studio.capture.color")
        {
            Settings = [Key.ColorFormat], Texts = ["studio.capture.color.note"], Words = ["HEX", "RGB", "OKLCH"],
        },
        new(Pane.Capture, "studio.capture.folder") { Settings = [Key.SaveFolder], Texts = ["studio.capture.saving"] },
        new(Pane.Capture, "studio.capture.name") { Settings = [Key.FileName], Texts = ["studio.capture.saving"] },
        new(Pane.Capture, "studio.capture.perApp") { Settings = [Key.FolderPerApp], Texts = ["studio.capture.perApp.note"] },

        new(Pane.Style, "studio.style.style")
        {
            Settings = [Key.Style],
            Texts = [.. Choices.Styles.All.SelectMany(style => new[] { StyleText(style), $"{StyleText(style)}.note" })],
        },
        new(Pane.Style, "studio.presets") { Settings = [Key.Presets], Texts = ["studio.presets.save"] },
        new(Pane.Style, "studio.style.follow")
        {
            Settings = [Key.FollowSystemCorners], Texts = ["studio.style.follow.note", "studio.style.shape"], Styles = s_shaped,
        },
        new(Pane.Style, "studio.style.radius") { Settings = [Key.CornerRadius], Texts = ["studio.style.shape"], Styles = s_shaped },
        new(Pane.Style, "studio.style.shadow")
        {
            Settings = [Key.Shadow],
            Texts = ["studio.style.shape", .. Choices.Shadows.All.Select(shadow => $"studio.shadow.{Choices.Shadows.Of(shadow)}")],
            Styles = s_shaped,
        },
        new(Pane.Style, "studio.style.padding")
        {
            Settings = [Key.ShadowRoom, Key.BackdropPadding], Texts = ["studio.style.padding.note"], Styles = s_shaped,
        },
        new(Pane.Style, "studio.style.background")
        {
            Settings = [Key.Backdrop, Key.BackdropColor, Key.BackdropPicture],
            Texts = [.. Choices.Backdrops.All.Select(backdrop => $"studio.backdrop.{Choices.Backdrops.Of(backdrop)}")],
            Styles = s_backdrop,
        },
        new(Pane.Style, "studio.style.ratio")
        {
            Settings = [Key.Ratio], Texts = ["studio.style.ratio.note"],
            Words = [.. Choices.Ratios.All.Where(ratio => ratio != OutputRatio.Free).Select(Choices.Ratios.Of)], Styles = s_backdrop,
        },
        new(Pane.Style, "studio.style.watermark")
        {
            Settings = [Key.Watermark], Texts = ["studio.style.watermark.note"], Styles = s_backdrop,
        },
        new(Pane.Style, "studio.style.format")
        {
            Settings = [Key.Format], Texts = ["studio.style.output"],
            Words = [.. Choices.Formats.All.Select(format => format.DisplayName())],
        },
        new(Pane.Style, "studio.style.quality") { Settings = [Key.Quality], Texts = ["studio.style.output"] },
        new(Pane.Style, "studio.style.scale") { Settings = [Key.Scale], Texts = ["studio.scale.native", "studio.scale.single"] },
        new(Pane.Style, "studio.style.copy") { Settings = [Key.CopyWhenSaving], Texts = ["studio.style.output"] },

        new(Pane.Recording, "movie.format")
        {
            Settings = [Key.RecordFormat],
            Texts = [.. Choices.RecordFormats.All.Select(format => $"record.format.{Choices.RecordFormats.Of(format)}")],
            Words = ["MP4", "H.264", "HEVC", "H.265", "GIF", "WebP", "APNG"],
        },
        new(Pane.Recording, "record.rate") { Settings = [Key.RecordRate], Words = ["FPS"] },
        new(Pane.Recording, "studio.style.scale") { Settings = [Key.RecordScale], Texts = ["studio.scale.native", "studio.scale.single"] },
        new(Pane.Recording, "record.systemSound") { Settings = [Key.RecordsSystemSound], Texts = ["studio.recording.sound"] },
        new(Pane.Recording, "record.microphone")
        {
            Settings = [Key.RecordsMicrophone, Key.Microphone], Texts = ["studio.recording.sound", "studio.recording.microphone"],
        },
        new(Pane.Recording, "record.camera")
        {
            Settings = [Key.ShowsCamera, Key.Camera, Key.CameraShape, Key.CameraIsMirrored],
            Texts =
            [
                "studio.recording.camera.note", "studio.recording.camera", "record.camera.shape", "record.camera.mirrored",
                .. Choices.CameraShapes.All.Select(shape => $"record.camera.shape.{Choices.CameraShapes.Of(shape)}"),
            ],
            Words = ["Webcam"],
        },
        new(Pane.Recording, "record.pointer") { Settings = [Key.RecordsPointer] },
        new(Pane.Recording, "record.clicks") { Settings = [Key.ShowsClicks], Texts = ["studio.recording.clicks.note"] },
        new(Pane.Recording, "record.keys")
        {
            Settings = [Key.ShownKeys],
            Texts =
            [
                .. Choices.ShownKeys.All.Select(Choices.ShownKeys.Of)
                    .SelectMany(name => new[] { $"record.keys.{name}", $"studio.recording.keys.{name}" }),
            ],
        },
        new(Pane.Recording, "record.countdown") { Settings = [Key.Countdown], Texts = ["record.countdown.none"] },
        new(Pane.Recording, "studio.recording.copy") { Settings = [Key.CopyRecording], Texts = ["studio.recording.copy.note"] },
        new(Pane.Recording, "replay")
        {
            Settings = [Key.Replay, Key.ReplaySeconds], Texts = ["studio.recording.replay.note", "studio.recording.replay.seconds"],
        },

        new(Pane.Translation, "translation.target") { Settings = [TranslationKey.Target], Texts = ["translation.languages"] },
        new(Pane.Translation, "translation.second") { Settings = [TranslationKey.Second], Texts = ["translation.languages"] },
        new(Pane.Translation, "translation.engine")
        {
            Settings = [TranslationKey.Engine],
            Texts = [.. Choices.Engines.All.SelectMany(engine => new[] { EngineText(engine), $"{EngineText(engine)}.note" })],
        },
        new(Pane.Translation, "translation.service")
        {
            Settings =
            [
                TranslationKey.CloudService, TranslationKey.LocalService, .. TranslationKey.OfAllServices(service => service.Region),
            ],
            Texts = ["translation.service.custom", "translation.region", "translation.region.note"],
            // What people call some of them without knowing whose they are.
            Words = [.. TranslationKey.Services, "ChatGPT", "GPT", "Claude"],
            Engines = s_modelled,
        },
        new(Pane.Translation, "translation.key")
        {
            Texts =
            [
                "translation.key.prompt", "translation.key.get", "translation.connection", "translation.connect", "translation.disconnect",
                "translation.test",
            ],
            Words = ["API key"], Engines = s_modelled,
        },
        new(Pane.Translation, "translation.model")
        {
            Settings =
            [
                .. TranslationKey.OfAllServices(service => service.Model),
                .. TranslationKey.Assistants.Select(assistant => TranslationKey.OfAssistant(assistant).Model),
            ],
            Engines = s_thinking,
        },
        new(Pane.Translation, "translation.effort")
        {
            Settings =
            [
                .. TranslationKey.OfAllServices(service => service.Effort),
                .. TranslationKey.Assistants.Select(assistant => TranslationKey.OfAssistant(assistant).Effort),
            ],
            Texts = ["translation.effort.note"], Engines = s_thinking,
        },
        new(Pane.Translation, "translation.picture")
        {
            Settings = [.. TranslationKey.OfAllServices(service => service.SeesPicture)], Texts = ["translation.picture.note"],
            Engines = s_modelled,
        },
        new(Pane.Translation, "translation.advanced")
        {
            Settings =
            [
                .. TranslationKey.OfAllServices(service => service.Endpoint), .. TranslationKey.OfAllServices(service => service.Protocol),
                .. TranslationKey.OfAllServices(service => service.Temperature), .. TranslationKey.OfAllServices(service => service.Limit),
                .. TranslationKey.OfAllServices(service => service.Extras),
            ],
            Texts =
            [
                "translation.address.other", "translation.protocol", "translation.temperature", "translation.temperature.note",
                "translation.limit", "translation.limit.note", "translation.extras", "translation.extras.note",
            ],
            Words = ["Proxy", "JSON"], Engines = s_modelled,
        },
        new(Pane.Translation, "translation.assistant")
        {
            Settings = [TranslationKey.Assistant], Texts = ["translation.assistant.plan", "translation.engine.assistant.note"],
            Engines = s_assisted,
        },
        new(Pane.Translation, "translation.glossary") { Settings = [TranslationKey.Glossary], Texts = ["translation.glossary.note"] },
        new(Pane.Translation, "translation.excluded")
        {
            Settings = [TranslationKey.ExcludedApps], Texts = ["translation.excluded.note", "history.pane.excluded.add"],
            Engines = s_sending,
        },

        new(Pane.Privacy, "studio.privacy.pictures") { Texts = ["studio.privacy.pictures.note"] },
        new(Pane.Privacy, "studio.privacy.nobody") { Texts = ["studio.privacy.nobody.note"] },
        new(Pane.Privacy, "studio.privacy.network") { Texts = ["studio.privacy.network.note"], Words = ["GitHub"] },
        new(Pane.Privacy, "studio.privacy.models")
        {
            Settings = [TranslationKey.Consent], Texts = ["studio.privacy.models.note", "studio.privacy.models.stop"],
        },
        new(Pane.Privacy, "history.pane.keep")
        {
            Settings = [Key.KeepsHistory], Texts = ["studio.pane.history", "history.pane.keep.note", "history.pane.redacted"],
        },
        new(Pane.Privacy, "history.pane.days")
        {
            Settings = [Key.HistoryDays], Texts = ["studio.pane.history", "history.pane.days.forever", "history.pane.days.year"],
        },
        new(Pane.Privacy, "history.pane.size")
        {
            Settings = [Key.HistoryGigabytes], Texts = ["studio.pane.history", "history.pane.size.none"], Words = ["GB"],
        },
        new(Pane.Privacy, "history.pane.text")
        {
            Settings = [Key.HistoryReadsText], Texts = ["studio.pane.history", "history.pane.text.note"],
        },
        new(Pane.Privacy, "history.pane.excluded")
        {
            Settings = [Key.HistoryExcludedApps],
            Texts = ["studio.pane.history", "history.pane.excluded.note", "history.pane.excluded.add"],
        },
        new(Pane.Privacy, "history.pane.used")
        {
            Texts = ["studio.pane.history", "history.pane.show", "history.pane.deleteAll"],
        },
        new(Pane.Privacy, "history.pane.asks") { Settings = [Key.HistoryAsks], Texts = ["studio.pane.history"] },
        new(Pane.Privacy, "studio.updates.automatic") { Settings = [Key.CheckForUpdates], Texts = ["studio.updates.automatic.note"] },

        new(Pane.About, "studio.updates.check") { Settings = [Key.LastUpdateCheck], Texts = ["studio.updates.window"] },
        new(Pane.About, "studio.updates.automatic") { Settings = [Key.CheckForUpdates], Texts = ["studio.updates.automatic.note"] },
        new(Pane.About, "studio.about.source") { Words = ["GitHub"] },
        new(Pane.About, "studio.about.license") { Words = ["MIT"] },
        new(Pane.About, "studio.about.parts"),
    ];

    /// <summary>The key of the name of somebody who translates.</summary>
    public static string EngineText(TranslationEngine engine) => $"translation.engine.{Choices.Engines.Of(engine)}";

    /// <summary>The key of the name of a style.</summary>
    public static string StyleText(OutputStyle style) => $"studio.style.{Choices.Styles.Of(style)}";
}
