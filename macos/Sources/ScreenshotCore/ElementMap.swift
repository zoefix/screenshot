import CScreenshotCore

/// Finds buttons, fields, cards and other boxes in a picture of the screen. Keeps the edges found, not the picture.
public final class ElementMap: Sendable {
    /// More boxes than ever lie inside each other.
    private static let capacity = 32

    // The core never changes a finished map, so any number of threads may read it.
    nonisolated(unsafe) private let handle: OpaquePointer

    /// Analyses the picture, which takes some milliseconds. `scale` is the number of pixels per point.
    public init(screen: PixelImage, scale: Double) throws {
        var screen = screen.core
        guard let handle = sc_elements_create(&screen, scale) else { throw CoreError.invalidArgument }
        self.handle = handle
    }

    deinit { sc_elements_free(handle) }

    /// The boxes around a pixel, smallest first, all inside `bounds`. The bounds themselves are not among them.
    public func elements(atX x: Int, y: Int, within bounds: PixelRect) -> [PixelRect] {
        let bounds = ScRect(
            x: Int32(clamping: bounds.x), y: Int32(clamping: bounds.y),
            width: Int32(clamping: bounds.width), height: Int32(clamping: bounds.height))
        let boxes = [ScRect](unsafeUninitializedCapacity: Self.capacity) { buffer, count in
            count = sc_elements_at(
                handle, Int32(clamping: x), Int32(clamping: y), bounds, buffer.baseAddress, Self.capacity)
        }
        return boxes.map { PixelRect(x: Int($0.x), y: Int($0.y), width: Int($0.width), height: Int($0.height)) }
    }
}
