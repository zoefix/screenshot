import AppKit
import ScreenshotCore
import ScreenshotKit

/// Everything about the marks that needs a mouse otherwise: choosing one, putting one down and making it larger.
extension MarkController {
    /// All of them, the oldest first.
    public var marks: [ListedMark] { ListedMark.all(in: document) }

    /// Nil lets go of the one that is selected.
    public func select(_ id: UInt64?) {
        guard !isPressed else { return }
        interruptTyping()
        document.select(id: id)
        changed()
    }

    /// Opens the words of a text for typing.
    func open(_ id: UInt64) {
        guard !isPressed, document.text(id: id) != nil else { return }
        interruptTyping()
        type(id)
    }

    /// `key` is that of a text about a mark.
    func say(_ key: String, _ id: UInt64) {
        guard let mark = marks.first(where: { $0.id == id }) else { return }
        Announcement.say(L(key, mark.name))
    }

    func walk(_ step: Int, from id: UInt64?) -> Bool {
        let marks = marks, now = id.flatMap { id in marks.firstIndex { $0.id == id } }
        let next = now.map { $0 + step } ?? (step > 0 ? 0 : marks.count - 1)
        guard marks.indices.contains(next) else { return false }
        document.select(id: marks[next].id)
        changed()
        Announcement.say(marks[next].name)
        return true
    }

    /// The keys go on with what has been put down: they move it and make it larger.
    func place(over selection: MarkSelection?) -> Bool {
        if let selection, selection.tool == .text {
            type(selection.id)
            return true
        }
        let room = room()
        guard let tool, room.width > 0, room.height > 0 else { return false }
        let way = way(of: tool, around: freeMiddle(of: room), reach: (min(room.width, room.height) * 0.16).clamped(12, 90))
        document.begin(tool: tool, style: styles[tool], at: MarkPoint(way[0]))
        for point in way.dropFirst() { document.drag(to: MarkPoint(point), modifiers: MarkModifiers(proportional: false, fromCenter: false)) }
        guard let id = document.finish() else {
            changed()
            return false
        }
        if tool == .text {
            type(id)
            return true
        }
        // The lines of a pen are not selected by themselves.
        document.select(id: id)
        changed()
        say("access.mark.placed", id)
        return true
    }

    /// Where the pointer would go for a mark of a usual size.
    private func way(of tool: MarkTool, around middle: CGPoint, reach: CGFloat) -> [CGPoint] {
        func point(_ dx: CGFloat, _ dy: CGFloat) -> CGPoint { CGPoint(x: middle.x + dx * reach, y: middle.y + dy * reach) }
        return switch tool {
        case .arrow: [point(-1, 1), point(1, -1)]
        case .rectangle, .ellipse, .redaction, .spotlight: [point(-1.5, -1), point(1.5, 1)]
        case .pen, .highlighter: [point(-1.5, 0), point(1.5, 0)]
        case .magnifier: [middle, point(1, 0)]
        case .text, .counter, .stamp: [middle]
        }
    }

    /// In the middle of what can be seen, but not right on top of another mark.
    private func freeMiddle(of room: CGRect) -> CGPoint {
        let taken = marks.map { CGPoint(x: $0.area.midX, y: $0.area.midY) }
        var middle = CGPoint(x: room.midX, y: room.midY)
        for _ in 0..<20 where taken.contains(where: { hypot($0.x - middle.x, $0.y - middle.y) < 8 }) {
            middle = CGPoint(x: min(middle.x + 16, room.maxX), y: min(middle.y + 16, room.maxY))
        }
        return middle
    }

    /// Takes hold of what makes a mark larger to the right and downwards: the tip of an arrow, the edge of a magnifier, or the lower right
    /// corner. The lines of a pen have nothing like that.
    func pull(_ selection: MarkSelection, dx: Double, dy: Double) {
        let handles = selection.handles
        let tip = selection.tool == .arrow ? handles.first { $0.index == 1 } : handles.first { $0.direction == .bottomRight }
        guard let handle = tip ?? handles.first else { return NSSound.beep() }
        let isRound = selection.tool == .magnifier, start = handle.position
        document.grab(part: .handle(index: handle.index), at: start)
        document.drag(
            to: MarkPoint(x: start.x + (isRound ? dx + dy : dx), y: start.y + (isRound ? 0 : dy)),
            modifiers: MarkModifiers(proportional: false, fromCenter: false))
        _ = document.finish()
        if selection.tool == .text { measure(selection.id) }
    }
}
