import CoreGraphics
import Foundation
import ScreenshotKit

/// The small pictures of captures. Only a few of the last ones stay in memory, for whoever scrolls back.
final class HistoryThumbnails {
    private let store: CaptureStore
    private let cache = NSCache<NSString, CGImage>()

    init(_ store: CaptureStore) {
        self.store = store
        cache.totalCostLimit = 24_000_000
    }

    /// `side` is the longest one, in pixels. Another version stands for other pixels under the same identifier.
    func kept(_ id: String, version: Int, side: Int) -> CGImage? { cache.object(forKey: key(id, version, side)) }

    func load(_ entry: CaptureEntry, version: Int, side: Int) async -> CGImage? {
        guard let image = await Self.read(entry, store, side) else { return nil }
        cache.setObject(image, forKey: key(entry.id, version, side), cost: image.bytesPerRow * image.height)
        return image
    }

    func forgetAll() { cache.removeAllObjects() }

    private func key(_ id: String, _ version: Int, _ side: Int) -> NSString { "\(id) \(version) \(side)" as NSString }

    @concurrent
    private nonisolated static func read(_ entry: CaptureEntry, _ store: CaptureStore, _ side: Int) async -> CGImage? {
        // Whoever scrolls fast has passed most captures before it is their turn.
        guard !Task.isCancelled else { return nil }
        if let preview = store.preview(of: entry.id) { return HistoryPicture.read(preview, side: side) }
        // The image itself has to do then, but not one that takes up hundreds of megabytes.
        return entry.kind == .long ? nil : HistoryPicture.read(store.image(of: entry.id), side: side)
    }
}
