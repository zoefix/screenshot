import Foundation
import ScreenshotKit

extension RecordJob {
    /// Whether an encoder could do what it asks for. Jobs come from another process.
    var isSensible: Bool {
        let sides = 2...16_384
        guard sides.contains(width), sides.contains(height), width.isMultiple(of: 2), height.isMultiple(of: 2),
              (1...240).contains(framesPerSecond) else { return false }
        guard let area else { return true }
        return area.width >= 1 && area.height >= 1 && area.minX >= 0 && area.minY >= 0 && area.maxX.isFinite && area.maxY.isFinite
    }
}

extension URL {
    /// A folder the app has given this service access to.
    init(sharedFolder bookmark: Data) throws {
        var isStale = false
        guard let folder = try? URL(resolvingBookmarkData: bookmark, options: .withoutUI, bookmarkDataIsStale: &isStale) else {
            throw RecordError.badInput
        }
        self = folder
    }
}
