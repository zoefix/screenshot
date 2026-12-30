import CoreGraphics

/// Something that turns pages. Checks bring a page of their own.
protocol ScrollWheel {
    /// `points` lead toward the end of the page, or back if there are less than none. `place` is in desktop points.
    func turn(by points: Int, isHorizontal: Bool, at place: CGPoint)
}

/// The wheel of a mouse that is not there. macOS only lets it through with `ScrollPermission`, and drops it without a word otherwise.
struct SystemWheel: ScrollWheel {
    private let source: CGEventSource?

    init() {
        source = CGEventSource(stateID: .privateState)
        // The hands of the user count at any time.
        source?.localEventsSuppressionInterval = 0
    }

    func turn(by points: Int, isHorizontal: Bool, at place: CGPoint) {
        // Up and to the left count as more.
        let way = Int32(clamping: -points)
        let event = CGEvent(
            scrollWheelEvent2Source: source, units: .pixel, wheelCount: 2, wheel1: isHorizontal ? 0 : way, wheel2: isHorizontal ? way : 0, wheel3: 0)
        // The window at this place gets it, wherever the pointer is.
        event?.location = place
        // With a key that the user happens to hold down it would zoom instead.
        event?.flags = []
        event?.post(tap: .cgSessionEventTap)
    }
}
