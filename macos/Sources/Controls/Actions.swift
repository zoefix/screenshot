import AppIntents

// Shortcuts, Spotlight and Siri find all of these. Their texts are in `Resources/Controls/Texts.json`, by the English ones. The system
// reads them from the source while the app is built, so each has to stand here in full.

struct CaptureAction: AppIntent {
    static let title: LocalizedStringResource = "Take Screenshot"
    static let description = IntentDescription("Captures an area, a window or the whole screen, and copies the image.")

    @Parameter(title: "Capture", default: .area)
    var kind: CaptureKind

    @Parameter(title: "Delay in Seconds", default: 0, inclusiveRange: (0, 60))
    var delay: Int

    static var parameterSummary: some ParameterSummary {
        Summary("Capture \(\.$kind)") { \.$delay }
    }

    init() {}

    init(_ kind: CaptureKind) { self.kind = kind }

    func perform() async throws -> some IntentResult {
        try await Door.open("capture/\(kind.rawValue)" + (delay > 0 ? "?delay=\(delay)" : ""))
        return .result()
    }
}

struct TextAction: AppIntent {
    static let title: LocalizedStringResource = "Copy Text from Screen"
    static let description = IntentDescription("Select an area, and the text in it is copied.")

    func perform() async throws -> some IntentResult {
        try await Door.open("capture/text")
        return .result()
    }
}

struct TranslationAction: AppIntent {
    static let title: LocalizedStringResource = "Translate Screen"
    static let description = IntentDescription("Select an area, and the words in it change into your language.")

    func perform() async throws -> some IntentResult {
        try await Door.open("capture/translation")
        return .result()
    }
}

struct RecordingAction: AppIntent {
    static let title: LocalizedStringResource = "Record Screen"
    static let description = IntentDescription("Select what to record. The recording begins when you press the red button.")

    func perform() async throws -> some IntentResult {
        try await Door.open("capture/recording")
        return .result()
    }
}

struct StopAction: AppIntent {
    static let title: LocalizedStringResource = "Stop Recording"
    static let description = IntentDescription("Ends the recording of the screen and saves it.")

    func perform() async throws -> some IntentResult {
        try await Door.open("recording/stop")
        return .result()
    }
}

struct ReplayAction: AppIntent {
    static let title: LocalizedStringResource = "Save Instant Replay"
    static let description = IntentDescription("Saves what has just happened on the screen. Instant Replay has to be on.")

    func perform() async throws -> some IntentResult {
        try await Door.open("replay/save")
        return .result()
    }
}

struct ClipboardAction: AppIntent {
    static let title: LocalizedStringResource = "Use Image on Clipboard"
    static let description = IntentDescription("Opens the image on the clipboard to edit it, to pin it, or for its text.")

    @Parameter(title: "Action", default: .edit)
    var use: ClipboardUse

    static var parameterSummary: some ParameterSummary {
        Summary("\(\.$use) the image on the clipboard")
    }

    func perform() async throws -> some IntentResult {
        try await Door.open("clipboard/\(use.rawValue)")
        return .result()
    }
}

struct HistoryAction: AppIntent {
    static let title: LocalizedStringResource = "Show Screenshot History"
    static let description = IntentDescription("Opens the window with all captures that were kept.")

    func perform() async throws -> some IntentResult {
        try await Door.open("history")
        return .result()
    }
}
