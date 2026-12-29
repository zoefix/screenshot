/// A key that works while an area is being selected (spec/UI.md 2), for the overview in the settings.
nonisolated struct SelectionKey: Identifiable, Sendable {
    let caps: [String]
    /// Key of the text that explains it.
    let meaning: String

    var id: String { meaning }

    private static let arrows = "← ↑ ↓ →"

    static let all = [
        SelectionKey(caps: ["Return"], meaning: "studio.keys.copy"),
        SelectionKey(caps: ["S"], meaning: "action.save"),
        SelectionKey(caps: ["Esc"], meaning: "action.cancel"),
        SelectionKey(caps: ["F"], meaning: "action.style"),
        SelectionKey(caps: ["C"], meaning: "studio.keys.color"),
        SelectionKey(caps: ["Tab"], meaning: "studio.keys.level"),
        SelectionKey(caps: [arrows], meaning: "studio.keys.move"),
        SelectionKey(caps: ["⇧", arrows], meaning: "studio.keys.moveFar"),
        SelectionKey(caps: ["⌘", arrows], meaning: "studio.keys.resize"),
        SelectionKey(caps: ["Space"], meaning: "studio.keys.relocate"),
        SelectionKey(caps: ["⇧"], meaning: "studio.keys.proportional"),
        SelectionKey(caps: ["⌥"], meaning: "studio.keys.center"),
    ]
}
