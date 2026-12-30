import AppKit

/// Positions on the desktop are in points with the origin in the top left corner of the main display and y growing
/// down, as the window server and ScreenCaptureKit count.
nonisolated struct Display: Sendable, Equatable {
    var id: CGDirectDisplayID
    var frame: CGRect
    var scale: CGFloat
    /// It can show what is brighter than white.
    var showsLight = false

    /// A desktop position as a pixel of this display's picture.
    func pixel(at point: CGPoint) -> (x: Int, y: Int) {
        (Int(((point.x - frame.minX) * scale).rounded(.down)), Int(((point.y - frame.minY) * scale).rounded(.down)))
    }

    /// The closest position on a pixel boundary.
    func snapped(_ point: CGPoint) -> CGPoint {
        CGPoint(
            x: frame.minX + ((point.x - frame.minX) * scale).rounded() / scale,
            y: frame.minY + ((point.y - frame.minY) * scale).rounded() / scale)
    }

    func pixels(of rect: CGRect) -> CGRect {
        CGRect(
            x: ((rect.minX - frame.minX) * scale).rounded(), y: ((rect.minY - frame.minY) * scale).rounded(),
            width: (rect.width * scale).rounded(), height: (rect.height * scale).rounded())
    }
}

extension NSScreen {
    var display: Display {
        Display(
            id: displayID, frame: Desktop.flipped(frame), scale: backingScaleFactor,
            showsLight: maximumPotentialExtendedDynamicRangeColorComponentValue > 1)
    }
}

enum Desktop {
    /// AppKit counts from the bottom left corner of the main display. The conversion is its own inverse.
    static func flipped(_ rect: CGRect) -> CGRect {
        CGRect(x: rect.minX, y: mainHeight - rect.maxY, width: rect.width, height: rect.height)
    }

    static func flipped(_ point: CGPoint) -> CGPoint { CGPoint(x: point.x, y: mainHeight - point.y) }

    static var pointer: CGPoint { flipped(NSEvent.mouseLocation) }

    static func screen(at point: CGPoint) -> NSScreen? {
        NSScreen.screens.first { $0.display.frame.insetBy(dx: -0.5, dy: -0.5).contains(point) } ?? NSScreen.main
    }

    private static var mainHeight: CGFloat { NSScreen.screens.first?.frame.height ?? 0 }
}
