import Foundation

/// Every preference of the app. Studio shows them, the resident app follows them.
public enum Key {
    // General
    public static let language = PreferenceKey("language", AppLanguage.system)
    /// The resident app registers itself and writes back what the system decided.
    public static let launchAtLogin = PreferenceKey("launchAtLogin", false)
    public static let showThumbnail = PreferenceKey("showThumbnail", true)
    public static let thumbnailSide = PreferenceKey("thumbnailSide", ThumbnailSide.right)
    public static let thumbnailSeconds = PreferenceKey("thumbnailSeconds", 6)

    // Shortcuts
    public static let captureShortcut = PreferenceKey<HotKey?>("shortcut.capture", HotKey(keyCode: 18, modifiers: [.command, .shift]))
    public static let screenShortcut = PreferenceKey<HotKey?>("shortcut.screen", nil)
    public static let windowShortcut = PreferenceKey<HotKey?>("shortcut.window", nil)
    public static let repeatShortcut = PreferenceKey<HotKey?>("shortcut.repeat", nil)
    public static let recordShortcut = PreferenceKey<HotKey?>("shortcut.record", HotKey(keyCode: 19, modifiers: [.command, .shift]))
    /// Saves what the replay has kept.
    public static let replayShortcut = PreferenceKey<HotKey?>("shortcut.replay", nil)
    public static let delayedShortcut = PreferenceKey<HotKey?>("shortcut.delayed", nil)
    public static let textShortcut = PreferenceKey<HotKey?>("shortcut.text", nil)
    public static let translateShortcut = PreferenceKey<HotKey?>("shortcut.translate", nil)
    /// ⇧⌘3, ⇧⌘4 and ⇧⌘5 open this app instead of the system's screenshots.
    public static let replaceSystemShortcuts = PreferenceKey("shortcut.replaceSystem", false)

    // Capture
    public static let freezeScreen = PreferenceKey("capture.freeze", true)
    public static let detectElements = PreferenceKey("capture.detectElements", true)
    public static let excludeOwnWindows = PreferenceKey("capture.excludeOwnWindows", true)
    public static let hideDesktopIcons = PreferenceKey("capture.hideDesktopIcons", false)
    public static let showCursor = PreferenceKey("capture.showCursor", false)
    public static let captureDelay = PreferenceKey("capture.delay", 3)
    public static let colorFormat = PreferenceKey("capture.colorFormat", ColorFormat.hex)
    /// Empty means `AppPaths.defaultSaveFolder`.
    public static let saveFolder = PreferenceKey("capture.saveFolder", "")
    /// Empty means the localized default, `file.defaultTemplate`.
    public static let fileNameTemplate = PreferenceKey("capture.fileName", "")
    public static let folderPerApp = PreferenceKey("capture.folderPerApp", false)
    /// Files keep what is brighter than white, on displays that can show it.
    public static let brightCaptures = PreferenceKey("capture.hdr", false)
    /// A long capture may turn the page by itself. For that the app needs a permission that it has no other use for.
    public static let scrollsItself = PreferenceKey("capture.autoScroll", false)

    // Output style
    public static let outputStyle = PreferenceKey("style", OutputStyle.transparent)
    public static let followSystemCorners = PreferenceKey("style.followSystemCorners", true)
    public static let cornerRadius = PreferenceKey("style.cornerRadius", 16.0)
    public static let shadow = PreferenceKey("style.shadow", ShadowChoice.system)
    /// Of a transparent image, within `OutputLook.shadowRoom`. Half of what a system window has.
    public static let shadowRoom = PreferenceKey("style.shadowRoom", 28.0)
    public static let backdrop = PreferenceKey("style.backdrop", BackdropChoice.dawn)
    public static let backdropColor = PreferenceKey("style.backdropColor", "#E8ECF4")
    /// The identifier of a picture in `BackdropPictures`, empty as long as there is none. Only the resident app adds one.
    public static let backdropPicture = PreferenceKey("style.backdropPicture", "")
    public static let backdropPadding = PreferenceKey("style.backdropPadding", 56.0)
    public static let outputRatio = PreferenceKey("style.ratio", OutputRatio.free)
    /// A line of text on the backdrop, as the user has typed it. `Watermark.cleaned` tells what is left of it.
    public static let watermark = PreferenceKey("style.watermark", "")
    public static let stylePresets = PreferenceKey("style.presets", StylePresets())
    public static let imageFormat = PreferenceKey("output.format", ImageFormat.png)
    public static let imageQuality = PreferenceKey("output.quality", 0.9)
    public static let imageScale = PreferenceKey("output.scale", ImageScale.native)
    public static let colorProfile = PreferenceKey("output.colorProfile", ColorProfile.srgb)
    public static let copyWhenSaving = PreferenceKey("output.copyWhenSaving", true)

    // Recording
    public static let recordFormat = PreferenceKey("record.format", RecordFormat.mp4)
    public static let recordRate = PreferenceKey("record.framesPerSecond", 60)
    public static let recordScale = PreferenceKey("record.scale", ImageScale.native)
    /// Seconds before a recording begins, 0 for none.
    public static let recordCountdown = PreferenceKey("record.countdown", 3)
    public static let recordSystemSound = PreferenceKey("record.systemSound", true)
    public static let recordMicrophone = PreferenceKey("record.microphone", false)
    /// The unique identifier of the microphone, empty for the one the system uses.
    public static let microphone = PreferenceKey("record.microphoneID", "")
    public static let recordPointer = PreferenceKey("record.pointer", true)
    public static let recordClicks = PreferenceKey("record.clicks", false)
    public static let recordCamera = PreferenceKey("record.camera", false)
    /// The unique identifier of the camera, empty for the one the system prefers.
    public static let camera = PreferenceKey("record.cameraID", "")
    public static let cameraShape = PreferenceKey("record.cameraShape", CameraShape.circle)
    /// As in a mirror, which is how people know themselves.
    public static let cameraMirrored = PreferenceKey("record.cameraMirrored", true)
    /// The diameter in points.
    public static let cameraSize = PreferenceKey("record.cameraSize", 144.0)
    public static let cameraCorner = PreferenceKey("record.cameraCorner", CameraCorner.bottomRight)
    public static let recordKeys = PreferenceKey("record.keys", ShownKeys.off)
    /// What is drawn during a recording goes away by itself after a few seconds.
    public static let drawingFades = PreferenceKey("record.drawingFades", false)
    public static let copyRecording = PreferenceKey("record.copy", true)

    // Replay
    /// The last seconds of a display are kept all the time, to save something that has just happened.
    public static let replay = PreferenceKey("replay", false)
    public static let replaySeconds = PreferenceKey("replay.seconds", 30)

    // Translation
    /// BCP 47, empty for the language of the app. `TranslationLanguages` knows what that comes to.
    public static let translateTarget = PreferenceKey("translate.target", "")
    /// For text that is in the first language already. Empty for one that suits it.
    public static let translateSecond = PreferenceKey("translate.second", "")
    public static let translateEngine = PreferenceKey("translate.engine", TranslationEngine.system)
    public static let translateView = PreferenceKey("translate.view", TranslationView.translation)
    public static let cloudService = PreferenceKey("translate.cloud", ModelService.openAI)
    public static let localService = PreferenceKey("translate.local", ModelService.ollama)
    public static let assistant = PreferenceKey("translate.assistant", Assistant.codex)
    /// The computers and the assistants that the user allows to get pictures and texts, one on each line. This Mac needs no
    /// permission.
    public static let modelConsent = PreferenceKey("translate.consent", "")
    public static let glossary = PreferenceKey("translate.glossary", Glossary())
    /// Bundle identifiers of apps whose pictures never leave this Mac, one on each line.
    public static let modelExcludedApps = PreferenceKey("translate.excludedApps", "")

    /// Where the user has an account. Nil for what fits their country.
    public static func modelRegion(of service: ModelService) -> PreferenceKey<ModelRegion?> { key(service, "region", nil) }

    /// Nil for the one that suits the service best.
    public static func modelProtocol(of service: ModelService) -> PreferenceKey<ModelProtocol?> { key(service, "protocol", nil) }

    /// Another address than the usual one, such as that of a proxy. Empty if there is none.
    public static func modelEndpoint(of service: ModelService) -> PreferenceKey<String> { key(service, "endpoint", "") }

    /// With what is known about it.
    public static func model(of service: ModelService) -> PreferenceKey<ModelChoice> { key(service, "model", .none) }

    // How it works. Nil leaves that to the app.
    public static func modelEffort(of service: ModelService) -> PreferenceKey<ModelEffort?> { key(service, "effort", nil) }
    public static func modelTemperature(of service: ModelService) -> PreferenceKey<Double?> { key(service, "temperature", nil) }
    /// The longest answer in tokens.
    public static func modelLimit(of service: ModelService) -> PreferenceKey<Int?> { key(service, "limit", nil) }
    public static func modelSeesPicture(of service: ModelService) -> PreferenceKey<Bool> { key(service, "picture", true) }
    /// More fields for every request, as a JSON object.
    public static func modelExtras(of service: ModelService) -> PreferenceKey<String> { key(service, "extras", "") }

    private static func key<Value>(_ service: ModelService, _ name: String, _ value: Value) -> PreferenceKey<Value> {
        PreferenceKey("translate.\(service.rawValue).\(name)", value)
    }

    /// What an assistant thinks with, and how hard. Empty for what is usual.
    public static func assistantModel(of assistant: Assistant) -> PreferenceKey<String> {
        PreferenceKey("translate.assistant.\(assistant.rawValue).model", "")
    }

    public static func assistantEffort(of assistant: Assistant) -> PreferenceKey<String> {
        PreferenceKey("translate.assistant.\(assistant.rawValue).effort", "")
    }

    // History
    public static let keepsHistory = PreferenceKey("history.enabled", true)
    /// 0 means forever.
    public static let historyDays = PreferenceKey("history.days", 30)
    /// 0 means no limit.
    public static let historyGigabytes = PreferenceKey("history.gigabytes", 2)
    /// Reads the text in every capture, to search for it later.
    public static let historyReadsText = PreferenceKey("history.readsText", false)
    /// Bundle identifiers of apps whose windows are never kept, one per line.
    public static let historyExcludedApps = PreferenceKey("history.excludedApps", "")

    // Updates
    public static let checkForUpdates = PreferenceKey("updates.automatic", true)
    /// Seconds since 1970.
    public static let lastUpdateCheck = PreferenceKey("updates.lastCheck", 0.0)
    public static let skippedVersion = PreferenceKey("updates.skipped", "")
    /// A `ReleaseInfo` as JSON, empty when there is nothing to offer.
    public static let availableUpdate = PreferenceKey("updates.available", "")
    /// The version to announce once after a successful update.
    public static let installedUpdate = PreferenceKey("updates.installed", "")

    // State the resident app publishes for Studio
    public static let onboardingDone = PreferenceKey("state.onboardingDone", false)
    /// Only the resident app can tell: the permission belongs to it, not to Studio.
    public static let screenPermission = PreferenceKey("state.screenPermission", false)
    /// Asked for by the resident app when the user wants the microphone in a recording.
    public static let microphonePermission = PreferenceKey("state.microphonePermission", AskedPermission.unknown)
    /// The same for the camera, and for seeing which keys are pressed.
    public static let cameraPermission = PreferenceKey("state.cameraPermission", AskedPermission.unknown)
    public static let keysPermission = PreferenceKey("state.keysPermission", AskedPermission.unknown)
    /// The display of the replay, as a UUID that stays the same when displays come and go.
    public static let replayDisplay = PreferenceKey("state.replayDisplay", "")
    /// The folder of a recording that is not finished, empty when there is none.
    public static let unfinishedRecording = PreferenceKey("state.unfinishedRecording", "")
    /// The versions of the app and of macOS for which the models that read text are ready.
    public static let readyToRead = PreferenceKey("state.readyToRead", "")
    /// What the last capture attempt during onboarding came to.
    public static let practiceCaptures = PreferenceKey("state.practiceCaptures", 0)
}
