import AppKit
import Canvas
import Observation

/// What is going to be left of an image, while the user is still choosing.
@Observable
final class CropModel {
    nonisolated enum Ratio: String, CaseIterable, Identifiable, Sendable {
        case free, original, square, fourThree, threeTwo, wide, tall

        var id: String { rawValue }

        /// Width divided by height, nil for any.
        func value(for bounds: CGSize) -> CGFloat? {
            switch self {
            case .free: nil
            case .original: bounds.width / max(bounds.height, 1)
            case .square: 1
            case .fourThree: 4 / 3
            case .threeTwo: 3 / 2
            case .wide: 16 / 9
            case .tall: 9 / 16
            }
        }
    }

    private(set) var model: AreaModel
    private(set) var ratio = Ratio.free
    private let scale: CGFloat

    init(area: CGRect, bounds: CGRect, scale: CGFloat) {
        self.scale = scale
        model = AreaModel(bounds: bounds)
        model.select(area)
    }

    /// On whole pixels.
    var area: CGRect {
        let rect = model.rect ?? model.bounds
        let left = (rect.minX * scale).rounded(), top = (rect.minY * scale).rounded()
        let width = max(1, (rect.maxX * scale).rounded() - left), height = max(1, (rect.maxY * scale).rounded() - top)
        return CGRect(x: left / scale, y: top / scale, width: width / scale, height: height / scale).intersection(model.bounds)
    }

    /// The largest area with these proportions that fits into the current one, in its middle.
    func choose(_ ratio: Ratio) {
        self.ratio = ratio
        guard let value = ratio.value(for: model.bounds.size), let rect = model.rect else { return }
        let width = min(rect.width, rect.height * value), height = width / value
        model.select(CGRect(x: rect.midX - width / 2, y: rect.midY - height / 2, width: width, height: height))
    }

    func reset() {
        ratio = .free
        model.select(model.bounds)
    }

    // MARK: Pointer

    /// `reach` is how near a handle the pointer has to be, in points of the image.
    func pointerDown(at point: CGPoint, reach: CGFloat) { _ = model.beginAdjusting(at: point, reach: reach) }

    func pointerDragged(to point: CGPoint, proportional: Bool, fromCenter: Bool) {
        var modifiers = AreaModel.Modifiers()
        if proportional || ratio != .free { modifiers.insert(.proportional) }
        if fromCenter { modifiers.insert(.fromCenter) }
        model.continueDrag(to: point, modifiers)
    }

    func pointerUp() { model.endDrag() }

    func nudge(dx: CGFloat, dy: CGFloat) { model.nudge(dx: dx / scale, dy: dy / scale) }

    /// Moves the right and bottom edges, in pixels. With a ratio both of them go along.
    func grow(dx: CGFloat, dy: CGFloat) {
        guard let value = ratio.value(for: model.bounds.size), let rect = model.rect else {
            return model.grow(dx: dx / scale, dy: dy / scale, step: 1 / scale)
        }
        let limit = min(model.bounds.maxX - rect.minX, (model.bounds.maxY - rect.minY) * value)
        let width = (rect.width + (dx + dy * value) / scale).clamped(1 / scale, limit)
        model.select(CGRect(x: rect.minX, y: rect.minY, width: width, height: width / value))
    }

    func cursor(at point: CGPoint, reach: CGFloat) -> NSCursor {
        if case .moving = model.drag { return .closedHand }
        if let handle = model.handle(at: point, reach: reach) { return handle.cursor }
        return model.rect?.contains(point) == true ? .openHand : .arrow
    }
}
