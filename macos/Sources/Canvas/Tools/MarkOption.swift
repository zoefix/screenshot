import Foundation
import ScreenshotCore
import ScreenshotKit

/// Something about a mark that the user can choose, as buttons in a row. Each tool offers only what it needs.
public struct MarkOption: Identifiable {
    public struct Choice: Identifiable {
        public let id: String
        public let name: String
        public let picture: Picture
        let isChosen: (MarkStyle) -> Bool
        let choose: (inout MarkStyle) -> Void
    }

    public enum Picture: Equatable {
        case symbol(String)
        /// A dot of this diameter.
        case dot(CGFloat)
        case color(UInt32)
        case text(String)
    }

    public let id: String
    public let choices: [Choice]

    public func chosen(in style: MarkStyle) -> String? { choices.first { $0.isChosen(style) }?.id }

    public func style(_ style: MarkStyle, choosing id: String) -> MarkStyle {
        var style = style
        choices.first { $0.id == id }?.choose(&style)
        return style
    }

    public static func options(for tool: MarkTool, _ style: MarkStyle) -> [MarkOption] {
        switch tool {
        case .arrow: [line, width, color]
        case .rectangle, .ellipse: [fill, width, color]
        case .pen: [width, color]
        case .highlighter: [thickness([14, 20, 28]), highlight]
        case .text: [background, alignment, thickness([15, 20, 28, 40]), color]
        case .counter: [thickness([22, 28, 38]), color]
        case .redaction: style.redaction == .solid ? [redaction, solidColor] : [redaction, strength]
        case .spotlight: [darkness]
        case .magnifier: [zoom]
        case .stamp: [stamp, thickness([28, 40, 64])]
        }
    }

    /// Red first: it is what people look for in a screenshot.
    public static let colors: [(key: String, value: UInt32)] = [
        ("red", 0xFF453A), ("orange", 0xFF9F0A), ("yellow", 0xFFD60A), ("green", 0x30D158), ("blue", 0x0A84FF), ("purple", 0xBF5AF2),
        ("white", 0xFFFFFF), ("black", 0x1C1C1E),
    ]
    private static let highlights: [(key: String, value: UInt32)] = [
        ("yellow", 0xFFE066), ("green", 0xA8F0B0), ("blue", 0xA8D8FF), ("pink", 0xFFB8D9),
    ]
    public nonisolated static let stamps = ["👍", "👎", "✅", "❌", "❓", "❗️", "⭐️", "🔥", "🎉", "👀", "🐛", "💡"]

    /// The name says what is chosen and how much of it: the text of the button, or its place in the row.
    private static func number(
        _ id: String, _ values: [Double], _ path: WritableKeyPath<MarkStyle, Double>, _ picture: (Int, Double) -> Picture
    ) -> MarkOption {
        MarkOption(id: id, choices: values.enumerated().map { index, value in
            let picture = picture(index, value)
            let amount: String = if case .text(let text) = picture { text } else { String(index + 1) }
            return Choice(
                id: "\(value)", name: L("amount.\(id)", amount), picture: picture,
                isChosen: { abs($0[keyPath: path] - value) < 0.01 }, choose: { $0[keyPath: path] = value })
        })
    }

    private static func palette(_ id: String, _ colors: [(key: String, value: UInt32)]) -> MarkOption {
        MarkOption(id: id, choices: colors.map { key, value in
            Choice(id: key, name: L("marks.color.\(key)"), picture: .color(value), isChosen: { $0.color == value }, choose: { $0.color = value })
        })
    }

    private static func kind<Value: Equatable>(
        _ id: String, _ path: WritableKeyPath<MarkStyle, Value>, _ values: [(key: String, symbol: String, value: Value)]
    ) -> MarkOption {
        MarkOption(id: id, choices: values.map { key, symbol, value in
            Choice(
                id: key, name: L("marks.\(id).\(key)"), picture: .symbol(symbol), isChosen: { $0[keyPath: path] == value },
                choose: { $0[keyPath: path] = value })
        })
    }

    private static var color: MarkOption { palette("color", colors) }
    private static var highlight: MarkOption { palette("color", highlights) }
    private static var solidColor: MarkOption { palette("color", colors.filter { ["black", "white", "red"].contains($0.key) }) }
    private static var width: MarkOption { number("width", [2, 4, 6, 10], \.width) { index, _ in .dot([5, 8, 11, 15][index]) } }
    private static var strength: MarkOption { number("strength", [0.2, 0.5, 0.9], \.strength) { index, _ in .dot([6, 10, 14][index]) } }
    private static var darkness: MarkOption { number("darkness", [0.35, 0.5, 0.7], \.strength) { index, _ in .dot([6, 10, 14][index]) } }
    private static var zoom: MarkOption { number("zoom", [1.5, 2, 3, 4], \.zoom) { _, value in .text(value.formatted() + "×") } }
    private static func thickness(_ sizes: [Double]) -> MarkOption {
        number("size", sizes, \.size) { index, _ in .text(["S", "M", "L", "XL"][index]) }
    }
    private static var line: MarkOption {
        kind("line", \.line, [("arrow", "arrow.up.right", .arrow), ("bent", "arrow.turn.up.right", .bent), ("plain", "line.diagonal", .plain)])
    }
    private static var fill: MarkOption {
        kind("fill", \.fill, [("none", "square", .none), ("tinted", "square.lefthalf.filled", .tinted), ("solid", "square.fill", .solid)])
    }
    private static var background: MarkOption {
        kind("background", \.hasBackground, [("none", "character", false), ("filled", "character.square.fill", true)])
    }
    private static var alignment: MarkOption {
        kind("alignment", \.alignment, [
            ("leading", "text.alignleft", .leading), ("center", "text.aligncenter", .center), ("trailing", "text.alignright", .trailing),
        ])
    }
    private static var redaction: MarkOption {
        kind("redaction", \.redaction, [
            ("pixelate", "square.grid.3x3.fill", .pixelate), ("blur", "drop.halffull", .blur), ("solid", "rectangle.fill", .solid),
        ])
    }
    private static var stamp: MarkOption {
        MarkOption(id: "stamp", choices: stamps.map { emoji in
            Choice(id: emoji, name: emoji, picture: .text(emoji), isChosen: { $0.stamp == emoji }, choose: { $0.stamp = emoji })
        })
    }
}
