import CoreGraphics
import ScreenshotKit

/// The geometry of an area that the user draws, moves and resizes, without any interface: a selection on the desktop, in
/// desktop points, or what is left of an image that is cropped.
public nonisolated struct AreaModel: Equatable, Sendable {
    public enum Handle: CaseIterable, Sendable {
        case topLeft, top, topRight, right, bottomRight, bottom, bottomLeft, left

        /// Where the handle sits, as a fraction of the rectangle.
        public var anchor: CGPoint {
            switch self {
            case .topLeft: CGPoint(x: 0, y: 0)
            case .top: CGPoint(x: 0.5, y: 0)
            case .topRight: CGPoint(x: 1, y: 0)
            case .right: CGPoint(x: 1, y: 0.5)
            case .bottomRight: CGPoint(x: 1, y: 1)
            case .bottom: CGPoint(x: 0.5, y: 1)
            case .bottomLeft: CGPoint(x: 0, y: 1)
            case .left: CGPoint(x: 0, y: 0.5)
            }
        }
    }

    public enum Drag: Equatable, Sendable {
        case drawing(from: CGPoint)
        case moving(grip: CGPoint, original: CGRect)
        case resizing(Handle, original: CGRect)
    }

    public struct Modifiers: OptionSet, Sendable {
        public let rawValue: Int
        public init(rawValue: Int) { self.rawValue = rawValue }
        /// Keep the proportions, or a square for a new area.
        public static let proportional = Modifiers(rawValue: 1)
        public static let fromCenter = Modifiers(rawValue: 2)
        /// Move the whole area while drawing it.
        public static let relocating = Modifiers(rawValue: 4)
    }

    /// The whole desktop: an area may reach over several displays.
    public var bounds: CGRect
    public private(set) var rect: CGRect?
    public private(set) var drag: Drag?
    private var lastPoint = CGPoint.zero

    public init(bounds: CGRect) { self.bounds = bounds }

    public var isEmpty: Bool { rect.map { $0.width < 1 || $0.height < 1 } ?? true }

    public mutating func select(_ area: CGRect) {
        let visible = area.intersection(bounds)
        rect = visible.isNull || visible.isEmpty ? nil : visible
        drag = nil
    }

    public mutating func clear() {
        rect = nil
        drag = nil
    }

    // MARK: Pointer

    public mutating func beginDrawing(at point: CGPoint) {
        drag = .drawing(from: point)
        rect = CGRect(origin: point, size: .zero)
        lastPoint = point
    }

    /// Starts moving or resizing the existing area, or returns false when the point is outside of it.
    public mutating func beginAdjusting(at point: CGPoint, reach: CGFloat) -> Bool {
        guard let rect else { return false }
        if let handle = handle(at: point, reach: reach) {
            drag = .resizing(handle, original: rect)
        } else if rect.contains(point) {
            drag = .moving(grip: point, original: rect)
        } else {
            return false
        }
        lastPoint = point
        return true
    }

    public mutating func continueDrag(to point: CGPoint, _ modifiers: Modifiers = []) {
        guard let drag else { return }
        let point = CGPoint(x: point.x.clamped(bounds.minX, bounds.maxX), y: point.y.clamped(bounds.minY, bounds.maxY))
        defer { lastPoint = point }
        switch drag {
        case .drawing(let start):
            if modifiers.contains(.relocating) {
                let shift = CGVector(dx: point.x - lastPoint.x, dy: point.y - lastPoint.y)
                self.drag = .drawing(from: CGPoint(x: start.x + shift.dx, y: start.y + shift.dy))
                rect = rect.map { moved($0, by: shift) }
            } else {
                rect = drawn(from: start, to: point, modifiers)
            }
        case .moving(let grip, let original):
            rect = moved(original, by: CGVector(dx: point.x - grip.x, dy: point.y - grip.y))
        case .resizing(let handle, let original):
            rect = resized(original, handle, to: point, modifiers)
        }
    }

    public mutating func endDrag() {
        drag = nil
        if isEmpty { rect = nil }
    }

    /// `onlyDots` leaves the edges between the visible dots alone, for drawing close to them.
    public func handle(at point: CGPoint, reach: CGFloat, onlyDots: Bool = false) -> Handle? {
        guard let rect else { return nil }
        if onlyDots { return Handle.allCases.first { distance(point, position(of: $0, in: rect)) <= reach } }
        let corners: [Handle] = [.topLeft, .topRight, .bottomRight, .bottomLeft]
        if let corner = corners.first(where: { distance(point, position(of: $0, in: rect)) <= reach }) { return corner }
        guard rect.insetBy(dx: -reach / 2, dy: -reach / 2).contains(point) else { return nil }
        let edges: [(Handle, CGFloat)] = [
            (.left, abs(point.x - rect.minX)), (.right, abs(point.x - rect.maxX)),
            (.top, abs(point.y - rect.minY)), (.bottom, abs(point.y - rect.maxY)),
        ]
        // In a tiny area the edges must leave room for moving it.
        let limit = min(reach / 2, min(rect.width, rect.height) / 4)
        return edges.filter { $0.1 <= limit }.min { $0.1 < $1.1 }?.0
    }

    // MARK: Keyboard

    public mutating func nudge(dx: CGFloat, dy: CGFloat) {
        guard let rect else { return }
        self.rect = moved(rect, by: CGVector(dx: dx, dy: dy))
    }

    /// Moves the right and bottom edges.
    public mutating func grow(dx: CGFloat, dy: CGFloat, step: CGFloat) {
        guard let rect else { return }
        self.rect = CGRect(
            x: rect.minX, y: rect.minY,
            width: (rect.width + dx).clamped(step, bounds.maxX - rect.minX),
            height: (rect.height + dy).clamped(step, bounds.maxY - rect.minY))
    }

    // MARK: Geometry

    private func position(of handle: Handle, in rect: CGRect) -> CGPoint {
        CGPoint(x: rect.minX + rect.width * handle.anchor.x, y: rect.minY + rect.height * handle.anchor.y)
    }

    private func distance(_ a: CGPoint, _ b: CGPoint) -> CGFloat { hypot(a.x - b.x, a.y - b.y) }

    private func moved(_ rect: CGRect, by shift: CGVector) -> CGRect {
        CGRect(
            x: (rect.minX + shift.dx).clamped(bounds.minX, max(bounds.minX, bounds.maxX - rect.width)),
            y: (rect.minY + shift.dy).clamped(bounds.minY, max(bounds.minY, bounds.maxY - rect.height)),
            width: rect.width, height: rect.height)
    }

    private func drawn(from start: CGPoint, to point: CGPoint, _ modifiers: Modifiers) -> CGRect {
        var width = point.x - start.x, height = point.y - start.y
        if modifiers.contains(.proportional) {
            let side = max(abs(width), abs(height))
            width = width < 0 ? -side : side
            height = height < 0 ? -side : side
        }
        let isCentered = modifiers.contains(.fromCenter)
        let area = isCentered
            ? CGRect(x: start.x - abs(width), y: start.y - abs(height), width: abs(width) * 2, height: abs(height) * 2)
            : CGRect(x: min(start.x, start.x + width), y: min(start.y, start.y + height), width: abs(width), height: abs(height))
        guard modifiers.contains(.proportional) else { return area.intersection(bounds) }
        return fitted(area, around: CGPoint(x: isCentered ? 0.5 : width < 0 ? 1 : 0, y: isCentered ? 0.5 : height < 0 ? 1 : 0))
    }

    private func resized(_ original: CGRect, _ handle: Handle, to point: CGPoint, _ modifiers: Modifiers) -> CGRect {
        var left = original.minX, right = original.maxX, top = original.minY, bottom = original.maxY
        if handle.anchor.x == 0 { left = point.x }
        if handle.anchor.x == 1 { right = point.x }
        if handle.anchor.y == 0 { top = point.y }
        if handle.anchor.y == 1 { bottom = point.y }
        if modifiers.contains(.fromCenter) {
            if handle.anchor.x == 0 { right = original.midX * 2 - left }
            if handle.anchor.x == 1 { left = original.midX * 2 - right }
            if handle.anchor.y == 0 { bottom = original.midY * 2 - top }
            if handle.anchor.y == 1 { top = original.midY * 2 - bottom }
        }
        var area = CGRect(x: min(left, right), y: min(top, bottom), width: abs(right - left), height: abs(bottom - top))
        guard modifiers.contains(.proportional), original.width > 0, original.height > 0 else { return area.intersection(bounds) }
        area = proportional(area, to: original.width / original.height, handle)
        let isCentered = modifiers.contains(.fromCenter)
        return fitted(area, around: isCentered ? CGPoint(x: 0.5, y: 0.5) : CGPoint(x: 1 - handle.anchor.x, y: 1 - handle.anchor.y))
    }

    /// Makes the area as much smaller as it takes to be inside of the bounds without losing its proportions. `anchor` is the
    /// point of it that stays where it is, as a fraction.
    private func fitted(_ area: CGRect, around anchor: CGPoint) -> CGRect {
        let fixed = CGPoint(x: area.minX + area.width * anchor.x, y: area.minY + area.height * anchor.y)
        func share(_ low: CGFloat, _ high: CGFloat, _ length: CGFloat, _ part: CGFloat) -> CGFloat {
            guard length > 0 else { return 1 }
            let before = part > 0 ? low / (length * part) : .infinity, after = part < 1 ? high / (length * (1 - part)) : .infinity
            return max(min(before, after), 0)
        }
        let factor = min(
            1, share(fixed.x - bounds.minX, bounds.maxX - fixed.x, area.width, anchor.x),
            share(fixed.y - bounds.minY, bounds.maxY - fixed.y, area.height, anchor.y))
        let width = area.width * factor, height = area.height * factor
        return CGRect(x: fixed.x - width * anchor.x, y: fixed.y - height * anchor.y, width: width, height: height).intersection(bounds)
    }

    private func proportional(_ area: CGRect, to ratio: CGFloat, _ handle: Handle) -> CGRect {
        var size = area.size
        switch handle {
        case .left, .right: size.height = size.width / ratio
        case .top, .bottom: size.width = size.height * ratio
        default: if size.width / ratio > size.height { size.height = size.width / ratio } else { size.width = size.height * ratio }
        }
        // The side opposite of the handle stays where it is.
        let x = handle.anchor.x == 0 ? area.maxX - size.width : handle.anchor.x == 1 ? area.minX : area.midX - size.width / 2
        let y = handle.anchor.y == 0 ? area.maxY - size.height : handle.anchor.y == 1 ? area.minY : area.midY - size.height / 2
        return CGRect(origin: CGPoint(x: x, y: y), size: size)
    }
}
