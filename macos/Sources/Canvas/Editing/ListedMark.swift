import CoreGraphics
import Foundation
import ScreenshotCore

/// A mark the way somebody would tell about it: what it is, what it says and where it is. The document itself only knows what there is
/// to paint, which is nothing at all for a spotlight.
public nonisolated struct ListedMark: Equatable, Sendable {
    public let id: UInt64
    public let tool: MarkTool
    /// What is written in a text, the number of a counter, or the emoji of a stamp.
    public let words: String?
    /// In points of the document. Arrows and lines count as if they were as thin as can be.
    public let area: CGRect

    @MainActor public var name: String { [tool.name, words].compactMap { $0 }.joined(separator: " ") }

    /// Those of a document, the oldest first.
    @MainActor static func all(in document: MarkDocument) -> [ListedMark] {
        guard let saved = try? JSONDecoder().decode(SavedMarks.self, from: Data(document.toJson().utf8)) else { return [] }
        let tools = Dictionary(uniqueKeysWithValues: (MarkTool.toolbar + MarkTool.extra).map { ($0.key, $0) })
        return saved.marks.compactMap { mark in tools[mark.tool].flatMap { ListedMark(mark, $0) } }
    }

    private init?(_ mark: SavedMark, _ tool: MarkTool) {
        let points = (mark.points ?? []).filter { $0.count == 2 }.map { CGPoint(x: $0[0], y: $0[1]) }
        if let box = mark.area {
            area = CGRect(x: box.x, y: box.y, width: box.width, height: box.height)
        } else if let first = points.first, let last = points.last {
            switch tool {
            // Only the middle is known, and for a magnifier a point on its edge.
            case .counter, .stamp: area = Self.square(around: first, side: mark.style.size)
            case .magnifier: area = Self.square(around: first, side: 2 * hypot(last.x - first.x, last.y - first.y))
            default: area = points.reduce(CGRect(origin: first, size: .zero)) { $0.union(CGRect(origin: $1, size: .zero)) }
            }
        } else {
            return nil
        }
        id = mark.id
        self.tool = tool
        words = switch tool {
        case .text: mark.text.flatMap { $0.isEmpty ? nil : $0 }
        case .counter: String(mark.style.number)
        case .stamp: mark.style.stamp
        default: nil
        }
    }

    private static func square(around middle: CGPoint, side: CGFloat) -> CGRect {
        CGRect(x: middle.x - side / 2, y: middle.y - side / 2, width: side, height: side)
    }
}

/// The parts of a stored document that tell about its marks.
private nonisolated struct SavedMarks: Decodable {
    let marks: [SavedMark]
}

private nonisolated struct SavedMark: Decodable {
    struct Style: Decodable {
        let size: Double
        let number: Int
        let stamp: String
    }

    struct Box: Decodable {
        let x: Double
        let y: Double
        let width: Double
        let height: Double
    }

    let id: UInt64
    let tool: String
    let style: Style
    let points: [[Double]]?
    let area: Box?
    let text: String?
}
