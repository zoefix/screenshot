import AppKit

/// The way of something that a spring pulls to its place.
nonisolated struct SpringCurve: Equatable {
    /// Seconds for one swing, and how much is taken from it. With 1 nothing would swing at all.
    private static let response = 0.32, damping = 0.82
    /// After this time nobody sees it move any more.
    static let duration = 0.6

    var start: CGPoint
    var end: CGPoint
    /// What it still has from the hand that let it go, in points per second.
    var velocity = CGVector.zero

    func point(at time: Double) -> CGPoint {
        guard time < Self.duration else { return end }
        let rate = 2 * Double.pi / Self.response, decay = Self.damping * rate, swing = rate * (1 - Self.damping * Self.damping).squareRoot()
        func place(_ start: Double, _ end: Double, _ velocity: Double) -> Double {
            let way = start - end
            return end + exp(-decay * time) * (way * cos(swing * time) + (velocity + decay * way) / swing * sin(swing * time))
        }
        return CGPoint(x: place(start.x, end.x, velocity.dx), y: place(start.y, end.y, velocity.dy))
    }
}

/// Moves something along such a curve, picture by picture, until it is there or somebody takes hold of it.
final class SpringMotion: NSObject {
    private let curve: SpringCurve
    private let move: (CGPoint) -> Void
    private var link: CADisplayLink?
    private var beginning: CFTimeInterval?

    init(_ curve: SpringCurve, on window: NSWindow, move: @escaping (CGPoint) -> Void) {
        self.curve = curve
        self.move = move
        super.init()
        // The link keeps this object until it is stopped.
        link = window.displayLink(target: self, selector: #selector(step))
        link?.add(to: .main, forMode: .common)
    }

    func stop() {
        link?.invalidate()
        link = nil
    }

    @objc private func step(_ link: CADisplayLink) {
        let start = beginning ?? link.timestamp, time = link.targetTimestamp - start
        beginning = start
        move(curve.point(at: time))
        if time >= SpringCurve.duration { stop() }
    }
}
