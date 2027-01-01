using Screenshot.Studio.Keyboard;

namespace Screenshot.Studio.Preferences;

/// <summary>Every setting that the windows show. Names, standards and limits are those of windows/settings/src/keys.rs.</summary>
public static class Key
{
    // General
    public static Setting<Language> Language { get; } = Choice("language", Choices.Languages);
    public static Setting<bool> LaunchAtLogin { get; } = Flag("launchAtLogin", false);
    public static Setting<bool> ShowThumbnail { get; } = Flag("showThumbnail", true);
    public static Setting<ThumbnailSide> ThumbnailSide { get; } = Choice("thumbnailSide", Choices.Sides);
    public static Setting<int> ThumbnailSeconds { get; } = Whole("thumbnailSeconds", 6, 3, 60);

    // Hot keys
    public static Setting<HotKey?> CaptureKey { get; } = Keys("shortcut.capture", new HotKey(Modifiers.Control | Modifiers.Shift, '1'));
    public static Setting<HotKey?> ScreenKey { get; } = Keys("shortcut.screen", null);
    public static Setting<HotKey?> WindowKey { get; } = Keys("shortcut.window", null);
    public static Setting<HotKey?> RepeatKey { get; } = Keys("shortcut.repeat", null);
    public static Setting<HotKey?> DelayedKey { get; } = Keys("shortcut.delayed", null);
    public static Setting<HotKey?> TextKey { get; } = Keys("shortcut.text", null);

    /// <summary>Print Screen belongs to this app instead of the Snipping Tool.</summary>
    public static Setting<bool> ReplaceSystemKeys { get; } = Flag("shortcut.replaceSystem", false);

    // Capture
    public static Setting<bool> DetectElements { get; } = Flag("capture.detectElements", true);
    public static Setting<bool> ExcludeOwnWindows { get; } = Flag("capture.excludeOwnWindows", false);
    public static Setting<bool> HideDesktopIcons { get; } = Flag("capture.hideDesktopIcons", false);
    public static Setting<bool> ShowCursor { get; } = Flag("capture.showCursor", false);
    public static Setting<int> Delay { get; } = Whole("capture.delay", 3, 1, 60);
    public static Setting<ColorFormat> ColorFormat { get; } = Choice("capture.colorFormat", Choices.Colors);

    /// <summary>Empty for the usual one.</summary>
    public static Setting<string> SaveFolder { get; } = Text("capture.saveFolder", "");

    /// <summary>Empty for the text <c>file.defaultTemplate</c>.</summary>
    public static Setting<string> FileName { get; } = Text("capture.fileName", "");
    public static Setting<bool> FolderPerApp { get; } = Flag("capture.folderPerApp", false);

    // Style. Lengths are points, 96 of which make an inch.
    public static Setting<OutputStyle> Style { get; } = Choice("style", Choices.Styles);
    public static Setting<bool> FollowSystemCorners { get; } = Flag("style.followSystemCorners", true);
    public static Setting<double> CornerRadius { get; } = Number("style.cornerRadius", 16, 0, 64);
    public static Setting<ShadowChoice> Shadow { get; } = Choice("style.shadow", Choices.Shadows);
    public static Setting<double> ShadowRoom { get; } = Number("style.shadowRoom", 28, 0, 56);
    public static Setting<BackdropChoice> Backdrop { get; } = Choice("style.backdrop", Choices.Backdrops);
    public static Setting<string> BackdropColor { get; } = Text("style.backdropColor", "#E8ECF4");

    /// <summary>The name of a file in the folder of the backdrops, without its extension. Only the other program sets a new one.</summary>
    public static Setting<string> BackdropPicture { get; } = Text("style.backdropPicture", "");
    public static Setting<double> BackdropPadding { get; } = Number("style.backdropPadding", 56, 0, 240);
    public static Setting<OutputRatio> Ratio { get; } = Choice("style.ratio", Choices.Ratios);
    public static Setting<string> Watermark { get; } = Text("style.watermark", "");

    /// <summary>JSON in a text, for <c>StylePresets</c>.</summary>
    public static Setting<string> Presets { get; } = Text("style.presets", "[]");
    public static Setting<ImageFormat> Format { get; } = Choice("output.format", Choices.Formats);
    public static Setting<double> Quality { get; } = Number("output.quality", 0.9, 0.1, 1);
    public static Setting<ImageScale> Scale { get; } = Choice("output.scale", Choices.Scales);
    public static Setting<bool> CopyWhenSaving { get; } = Flag("output.copyWhenSaving", true);

    /// <summary>How each tool of the editor was used last, as JSON in a text. Nobody changes it by hand, so no page shows it.</summary>
    public static Setting<string> EditorMarkStyles { get; } = Text("editor.marks.styles", "");

    // History
    public static Setting<bool> KeepsHistory { get; } = Flag("history.enabled", true);

    /// <summary>0 for no limit, as for the next one.</summary>
    public static Setting<int> HistoryDays { get; } = Whole("history.days", 30, 0, 36_500);
    public static Setting<int> HistoryGigabytes { get; } = Whole("history.gigabytes", 2, 0, 100_000);

    /// <summary>Whether new captures are read, so that they can be found by what is written in them.</summary>
    public static Setting<bool> HistoryReadsText { get; } = Flag("history.readsText", false);

    /// <summary>For <c>ExcludedPrograms</c>: an identifier on each line.</summary>
    public static Setting<string> HistoryExcludedApps { get; } = Text("history.excludedApps", "");

    /// <summary>Whether there is a question before captures are deleted.</summary>
    public static Setting<bool> HistoryAsks { get; } = Flag("history.asksBeforeDeleting", true);

    // Updates
    public static Setting<bool> CheckForUpdates { get; } = Flag("updates.automatic", true);

    /// <summary>Seconds since 1970, or 0.</summary>
    public static Setting<double> LastUpdateCheck { get; } =
        new("updates.lastCheck", 0, raw => raw as double? ?? 0, value => value, isPublic: false);

    public static IReadOnlyList<Setting> All { get; } =
    [
        Language, LaunchAtLogin, ShowThumbnail, ThumbnailSide, ThumbnailSeconds,
        CaptureKey, ScreenKey, WindowKey, RepeatKey, DelayedKey, TextKey, ReplaceSystemKeys,
        DetectElements, ExcludeOwnWindows, HideDesktopIcons, ShowCursor, Delay, ColorFormat, SaveFolder, FileName, FolderPerApp,
        Style, FollowSystemCorners, CornerRadius, Shadow, ShadowRoom, Backdrop, BackdropColor, BackdropPicture, BackdropPadding, Ratio,
        Watermark, Presets, Format, Quality, Scale, CopyWhenSaving, EditorMarkStyles,
        KeepsHistory, HistoryDays, HistoryGigabytes, HistoryReadsText, HistoryExcludedApps, HistoryAsks,
        CheckForUpdates, LastUpdateCheck,
    ];

    private static Setting<bool> Flag(string name, bool standard) => new(name, standard, raw => raw as bool? ?? standard, value => value);

    private static Setting<double> Number(string name, double standard, double least, double most) =>
        new(
            name, standard, raw => raw is double number ? Math.Clamp(number, least, most) : standard,
            value => Math.Clamp(value, least, most));

    private static Setting<int> Whole(string name, int standard, int least, int most) =>
        new(
            name, standard, raw => raw is double number ? (int)Math.Clamp(number, least, most) : standard,
            value => (double)Math.Clamp(value, least, most));

    private static Setting<string> Text(string name, string standard) =>
        new(name, standard, raw => raw as string ?? standard, value => value);

    private static Setting<T> Choice<T>(string name, Names<T> names)
        where T : struct, Enum =>
        new(name, names.All[0], raw => names.Find(raw as string) ?? names.All[0], value => names.Of(value));

    /// <summary>One that would swallow normal typing counts as none.</summary>
    private static Setting<HotKey?> Keys(string name, HotKey? standard) => new(
        name, standard,
        raw => HotKey.TryParse(raw as string, out var key) && key.IsUsable ? key : null,
        value => value?.ToString());
}
