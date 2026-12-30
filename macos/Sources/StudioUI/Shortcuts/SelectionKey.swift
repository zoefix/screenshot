import ScreenshotKit

/// A key that works while an area is being selected (spec/UI.md 2), for the overview in the settings.
nonisolated struct SelectionKey: Identifiable, Sendable {
    let caps: [String]
    /// Key of the text that explains it.
    let meaning: String

    var id: String { meaning }

    /// For VoiceOver: the names of the keys, and what they do.
    var spokenText: String { caps.map { SpokenKeys.text(for: $0) }.joined(separator: " ") + ", " + L(meaning) }

    private static let arrows = "← ↑ ↓ →"

    static let all = [
        SelectionKey(caps: ["Return"], meaning: "studio.keys.copy"),
        SelectionKey(caps: ["S"], meaning: "action.save"),
        SelectionKey(caps: ["E"], meaning: "selection.edit"),
        SelectionKey(caps: ["P"], meaning: "selection.pin"),
        SelectionKey(caps: ["O"], meaning: "selection.read"),
        SelectionKey(caps: ["T"], meaning: "selection.translate"),
        SelectionKey(caps: ["L"], meaning: "selection.scroll"),
        SelectionKey(caps: ["R"], meaning: "selection.record"),
        SelectionKey(caps: ["1 – 0"], meaning: "keys.tools"),
        SelectionKey(caps: ["Space"], meaning: "access.mark.place"),
        SelectionKey(caps: ["Tab"], meaning: "access.walk"),
        SelectionKey(caps: ["D"], meaning: "access.size.type"),
        SelectionKey(caps: ["F"], meaning: "action.style"),
        SelectionKey(caps: ["M"], meaning: "keys.ruler"),
        SelectionKey(caps: ["Esc"], meaning: "action.cancel"),
        SelectionKey(caps: ["C"], meaning: "studio.keys.color"),
        SelectionKey(caps: ["Space"], meaning: "access.begin"),
        SelectionKey(caps: ["Tab"], meaning: "studio.keys.level"),
        SelectionKey(caps: [arrows], meaning: "studio.keys.move"),
        SelectionKey(caps: ["⇧", arrows], meaning: "studio.keys.moveFar"),
        SelectionKey(caps: ["⌘", arrows], meaning: "studio.keys.resize"),
        SelectionKey(caps: ["Space"], meaning: "studio.keys.relocate"),
        SelectionKey(caps: ["⇧"], meaning: "studio.keys.proportional"),
        SelectionKey(caps: ["⌥"], meaning: "studio.keys.center"),
        SelectionKey(caps: ["?"], meaning: "keys.all"),
    ]
}
