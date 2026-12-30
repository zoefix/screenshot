import ScreenshotCore
import ScreenshotKit

extension MarkTool {
    /// In the order of the toolbar and of the keys 1 to 9 and 0.
    public nonisolated static let toolbar: [MarkTool] = [
        .arrow, .rectangle, .ellipse, .pen, .highlighter, .text, .counter, .redaction, .spotlight, .magnifier,
    ]
    /// Behind the "more" button.
    public nonisolated static let extra: [MarkTool] = [.stamp]

    public var symbol: String {
        switch self {
        case .arrow: "arrow.up.right"
        case .rectangle: "rectangle"
        case .ellipse: "circle"
        case .pen: "pencil.tip"
        case .highlighter: "highlighter"
        case .text: "character.textbox"
        case .counter: "1.circle"
        case .redaction: "square.grid.3x3.square"
        case .spotlight: "rays"
        case .magnifier: "plus.magnifyingglass"
        case .stamp: "face.smiling"
        }
    }

    public var name: String { L("marks.tool.\(key)") }

    /// The digit that chooses the tool, or nil.
    public var digit: String? { Self.toolbar.firstIndex(of: self).map { String(($0 + 1) % 10) } }

    public init?(digit: String) {
        guard let tool = Self.toolbar.first(where: { $0.digit == digit }) else { return nil }
        self = tool
    }

    /// Stable, for texts and preferences.
    var key: String {
        switch self {
        case .arrow: "arrow"
        case .rectangle: "rectangle"
        case .ellipse: "ellipse"
        case .pen: "pen"
        case .highlighter: "highlighter"
        case .text: "text"
        case .counter: "counter"
        case .redaction: "redaction"
        case .spotlight: "spotlight"
        case .magnifier: "magnifier"
        case .stamp: "stamp"
        }
    }

    /// A click makes one of these; everything else is drawn by dragging.
    var isPlacedByClick: Bool { self == .text || self == .counter || self == .stamp }
}
