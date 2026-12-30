import Foundation
import ScreenshotCore
import ScreenshotKit

/// Remembers how each tool was used last.
public final class MarkStyles {
    private let key: PreferenceKey<String>
    private let preferences: Preferences
    private var styles: [String: StoredStyle]

    /// `name` is that of a preference. Whoever draws for another purpose has a memory of its own.
    public init(_ preferences: Preferences, name: String = "marks.styles") {
        self.preferences = preferences
        key = PreferenceKey(name, "")
        styles = (try? JSONDecoder().decode([String: StoredStyle].self, from: Data(preferences[key].utf8))) ?? [:]
    }

    public subscript(tool: MarkTool) -> MarkStyle {
        get { styles[tool.key]?.applied(to: markStyle(tool: tool)) ?? markStyle(tool: tool) }
        set {
            styles[tool.key] = StoredStyle(newValue)
            guard let data = try? JSONEncoder().encode(styles) else { return }
            preferences[key] = String(decoding: data, as: UTF8.self)
        }
    }
}

/// Everything optional: what an older or newer version wrote must not stand in the way.
private nonisolated struct StoredStyle: Codable {
    var color: UInt32?
    var width: Double?
    var size: Double?
    var strength: Double?
    var zoom: Double?
    var stamp: String?
    var hasBackground: Bool?
    var line: String?
    var fill: String?
    var alignment: String?
    var redaction: String?

    private static let lines: [String: MarkLine] = ["arrow": .arrow, "bent": .bent, "plain": .plain]
    private static let fills: [String: MarkFill] = ["none": MarkFill.none, "tinted": .tinted, "solid": .solid]
    private static let alignments: [String: MarkAlignment] = ["leading": .leading, "center": .center, "trailing": .trailing]
    private static let redactions: [String: MarkRedaction] = ["pixelate": .pixelate, "blur": .blur, "solid": .solid]

    init(_ style: MarkStyle) {
        color = style.color
        width = style.width
        size = style.size
        strength = style.strength
        zoom = style.zoom
        stamp = style.stamp
        hasBackground = style.hasBackground
        line = Self.lines.first { $0.value == style.line }?.key
        fill = Self.fills.first { $0.value == style.fill }?.key
        alignment = Self.alignments.first { $0.value == style.alignment }?.key
        redaction = Self.redactions.first { $0.value == style.redaction }?.key
    }

    func applied(to style: MarkStyle) -> MarkStyle {
        var style = style
        if let color { style.color = color & 0xFFFFFF }
        if let width { style.width = width.clamped(to: 1...40) }
        if let size { style.size = size.clamped(to: 8...200) }
        if let strength { style.strength = strength.clamped(to: 0...1) }
        if let zoom { style.zoom = zoom.clamped(to: 1...8) }
        if let stamp, MarkOption.stamps.contains(stamp) { style.stamp = stamp }
        if let hasBackground { style.hasBackground = hasBackground }
        if let line = line.flatMap({ Self.lines[$0] }) { style.line = line }
        if let fill = fill.flatMap({ Self.fills[$0] }) { style.fill = fill }
        if let alignment = alignment.flatMap({ Self.alignments[$0] }) { style.alignment = alignment }
        if let redaction = redaction.flatMap({ Self.redactions[$0] }) { style.redaction = redaction }
        return style
    }
}
