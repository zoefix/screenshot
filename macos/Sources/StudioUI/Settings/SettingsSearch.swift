import Foundation
import ScreenshotKit

/// Finds the panes whose settings mention what the user typed.
nonisolated enum SettingsSearch {
    struct Match: Identifiable, Equatable, Sendable {
        let pane: SettingsPane
        /// Names of the settings that matched, to show why the pane is listed.
        let settings: [String]

        var id: SettingsPane { pane }
    }

    /// Something a pane shows: the key of its name, the keys of texts around it and words that need no translation.
    struct Entry: Sendable {
        let name: String
        var texts: [String] = []
        var words: [String] = []
    }

    /// All words have to appear in the name of a pane or somewhere in one of its settings.
    static func matches(for query: String, text: (String) -> String = { L($0) }) -> [Match] {
        let words = query.split(whereSeparator: \.isWhitespace)
        guard !words.isEmpty else { return SettingsPane.allCases.map { Match(pane: $0, settings: []) } }
        return SettingsPane.allCases.compactMap { pane in
            let settings = entries(of: pane).compactMap { entry -> String? in
                let name = text(entry.name)
                let content = ([name] + entry.texts.map(text) + entry.words).joined(separator: "\n")
                return words.allSatisfy { content.localizedStandardContains($0) } ? name : nil
            }
            let isNamed = words.allSatisfy { text("studio.pane.\(pane.rawValue)").localizedStandardContains($0) }
            return settings.isEmpty && !isNamed ? nil : Match(pane: pane, settings: settings)
        }
    }

    static func entries(of pane: SettingsPane) -> [Entry] {
        switch pane {
        case .general: general
        case .shortcuts: shortcuts
        case .capture: capture
        case .recording: recording
        case .style: style
        case .translation: translation
        case .history: history
        case .privacy: privacy
        case .about: about
        }
    }

    private static let general = [
        Entry(name: "studio.general.language", texts: ["studio.language.system"], words: ["English", "日本語", "中文"]),
        Entry(name: "studio.general.login"),
        Entry(
            name: "studio.general.thumbnail.show",
            texts: ["studio.general.thumbnail", "studio.general.thumbnail.note"]),
        Entry(name: "studio.general.thumbnail.side"),
        Entry(name: "studio.general.thumbnail.seconds"),
    ]

    private static let shortcuts = ShortcutSlot.allCases.map { Entry(name: "studio.shortcut.\($0.rawValue)") } + [
        Entry(name: "studio.shortcuts.replace", texts: ["studio.shortcuts.replace.note"]),
        Entry(
            name: "studio.keys.title", texts: SelectionKey.all.map(\.meaning), words: SelectionKey.all.flatMap(\.caps)),
    ]

    private static let capture = [
        Entry(name: "studio.capture.freeze", texts: ["studio.capture.freeze.note"]),
        Entry(name: "studio.capture.detect", texts: ["studio.capture.detect.note"]),
        Entry(name: "studio.capture.excludeOwn", texts: ["studio.capture.excludeOwn.note"]),
        Entry(name: "studio.capture.icons"),
        Entry(name: "studio.capture.pointer"),
        Entry(name: "studio.capture.scrolls", texts: ["studio.capture.scrolls.note"]),
        Entry(name: "studio.capture.delay"),
        Entry(name: "studio.capture.color", texts: ["studio.capture.color.note"], words: ["HEX", "RGB", "OKLCH"]),
        Entry(name: "studio.capture.folder"),
        Entry(name: "studio.capture.name"),
        Entry(name: "studio.capture.perApp", texts: ["studio.capture.perApp.note"]),
    ] + (Machine.capturesLight ? [Entry(name: "studio.capture.hdr", texts: ["studio.capture.hdr.note"], words: ["HDR"])] : [])

    private static let recording = [
        Entry(
            name: "movie.format", texts: RecordFormat.allCases.map { "record.format.\($0.rawValue)" },
            words: RecordFormat.allCases.map(\.name)),
        Entry(name: "record.rate"),
        Entry(name: "studio.style.scale"),
        Entry(name: "record.systemSound", texts: ["studio.recording.sound"]),
        Entry(name: "record.microphone", texts: ["studio.recording.sound", "studio.recording.microphone"]),
        Entry(name: "record.camera", texts: [
            "studio.recording.camera.note", "studio.recording.camera", "record.camera.shape", "record.camera.mirrored",
        ]),
        Entry(name: "record.pointer"),
        Entry(name: "record.clicks", texts: ["studio.recording.clicks.note"]),
        Entry(name: "record.keys", texts: ShownKeys.allCases.flatMap { ["record.keys.\($0.rawValue)", "studio.recording.keys.\($0.rawValue)"] }),
        Entry(name: "record.countdown"),
        Entry(name: "studio.recording.copy", texts: ["studio.recording.copy.note"]),
        Entry(name: "replay", texts: ["studio.recording.replay.note", "studio.recording.replay.seconds"]),
    ]

    private static let ratios: [String] = OutputRatio.allCases.filter { $0 != .free }.map(\.rawValue)
    private static let style = [
        Entry(name: "studio.style.style", texts: OutputStyle.allCases.flatMap {
            ["studio.style.\($0.rawValue)", "studio.style.\($0.rawValue).note"]
        }),
        Entry(name: "studio.presets", texts: ["studio.presets.save"]),
        Entry(name: "studio.style.follow", texts: ["studio.style.follow.note"]),
        Entry(name: "studio.style.radius"),
        Entry(name: "studio.style.shadow", texts: ShadowChoice.allCases.map { "studio.shadow.\($0.rawValue)" }),
        Entry(name: "studio.style.background", texts: BackdropChoice.allCases.map { "studio.backdrop.\($0.rawValue)" }),
        Entry(name: "studio.style.padding", texts: ["studio.style.padding.note"]),
        Entry(name: "studio.style.ratio", texts: ["studio.style.ratio.note"], words: ratios),
        Entry(name: "studio.style.watermark", texts: ["studio.style.watermark.note"]),
        Entry(name: "studio.style.format", words: ImageFormat.allCases.map(\.displayName)),
        Entry(name: "studio.style.quality"),
        Entry(name: "studio.style.scale", texts: ImageScale.allCases.map { "studio.scale.\($0.rawValue)" }),
        Entry(name: "studio.style.colors", texts: ColorProfile.allCases.map { "studio.colors.\($0.rawValue)" }),
        Entry(name: "studio.style.copy"),
    ]

    private static let translation = [
        Entry(name: "translation.target", texts: ["translation.languages"]),
        Entry(name: "translation.second"),
        Entry(
            name: "translation.engine",
            texts: TranslationEngine.allCases.flatMap { ["translation.engine.\($0.rawValue)", "translation.engine.\($0.rawValue).note"] }),
        Entry(name: "translation.service", words: ModelService.all.compactMap(\.name) + ["ChatGPT", "Claude", "GPT", "Moonshot", "Zhipu", "xAI"]),
        Entry(name: "translation.protocol", words: ModelProtocol.allCases.map(\.title)),
        Entry(name: "translation.assistant", words: Assistant.allCases.flatMap { [$0.name, $0.company, $0.rawValue] }),
        Entry(name: "translation.key", words: ["API"]),
        Entry(name: "translation.model"),
        Entry(name: "translation.effort", texts: ["translation.effort.note"], words: ["Thinking", "Reasoning"]),
        Entry(name: "translation.picture"),
        Entry(name: "translation.temperature", words: ["Temperature"]),
        Entry(name: "translation.limit", words: ["Tokens"]),
        Entry(name: "translation.extras", words: ["JSON"]),
        Entry(name: "translation.packs", texts: ["translation.packs.note"]),
        Entry(name: "translation.glossary", texts: ["translation.glossary.note"]),
        Entry(name: "translation.excluded", texts: ["translation.excluded.note"]),
    ]

    private static let history = [
        Entry(name: "history.pane.keep", texts: ["history.pane.keep.note"]),
        Entry(name: "history.pane.days", texts: ["history.pane.days.forever", "history.pane.days.year"]),
        Entry(name: "history.pane.size", texts: ["history.pane.size.none"], words: ["GB"]),
        Entry(name: "history.pane.text", texts: ["history.pane.text.note"]),
        Entry(name: "history.pane.excluded", texts: ["history.pane.excluded.note"]),
        Entry(name: "history.pane.used", texts: ["history.pane.show", "history.pane.deleteAll"]),
        Entry(name: "history.pane.asks"),
    ]

    private static let privacy = [
        Entry(name: "permission.screen.name", texts: ["studio.privacy.permission", "studio.privacy.purpose"]),
        Entry(name: "record.microphone", texts: ["studio.privacy.onDemand", "studio.privacy.microphone.purpose"]),
        Entry(name: "record.camera", texts: ["studio.privacy.onDemand", "studio.privacy.camera.purpose"]),
        Entry(name: "studio.privacy.keys", texts: ["studio.privacy.onDemand", "studio.privacy.keys.purpose"]),
        Entry(name: "studio.privacy.network", texts: ["studio.privacy.network.note"]),
        Entry(name: "studio.updates.automatic"),
    ]

    private static let about = [
        Entry(name: "studio.updates.check", texts: ["studio.updates.window"]),
        Entry(name: "studio.updates.automatic", texts: ["studio.updates.automatic.note"]),
        Entry(name: "studio.about.source", words: ["GitHub"]),
        Entry(name: "studio.about.license", words: ["MIT"]),
        Entry(name: "studio.about.parts"),
        Entry(name: "studio.about.identifier", words: [AppIdentity.bundleID]),
    ]
}
