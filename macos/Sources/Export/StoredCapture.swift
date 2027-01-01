import Foundation
import ScreenshotCore
import ScreenshotKit

/// A capture from the history: its pixels, and apart from them what was done to them.
public struct StoredCapture: Sendable {
    public var entry: CaptureEntry
    public var original: ImageContent
    /// In points of the picture, always with a frame.
    public var marks: MarkDocument

    /// Reads and decodes the picture, which takes a moment for a large one.
    public init(_ entry: CaptureEntry, in store: CaptureStore) throws {
        self.entry = entry
        original = try StoredImage.load(store.image(of: entry.id), scale: entry.scale, isShaped: entry.isShaped)
        marks = try Self.marks(of: entry, in: store)
    }

    /// Fails when there are some and nobody can read them: they may cover something that was not meant to be seen.
    public static func marks(of entry: CaptureEntry, in store: CaptureStore) throws -> MarkDocument {
        let stored = store.marks(of: entry.id).flatMap { try? MarkDocument.fromJson(text: $0) }
        if let stored, stored.frame() != nil { return stored }
        guard !entry.hasMarks else { throw ExportError.unreadable }
        return MarkDocument.forPicture(width: Double(entry.width) / entry.scale, height: Double(entry.height) / entry.scale)
    }

    @concurrent
    public static func load(_ entry: CaptureEntry, in store: CaptureStore) async throws -> StoredCapture { try StoredCapture(entry, in: store) }

    /// Turned, cropped and with its marks painted into it, but without the look around it.
    public func finished() throws -> ImageContent { try original.edited(with: marks) }
}
