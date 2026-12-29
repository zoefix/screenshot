import CoreGraphics
import Export
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Turns what was captured into the files of the history.
nonisolated struct HistoryWriter: Sendable {
    private let store: CaptureStore
    private let exporter: ImageExporter

    @MainActor
    init(store: CaptureStore, preferences: Preferences, style: OutputStyle) {
        self.store = store
        exporter = ImageExporter(settings: ExportSettings(preferences, style: style), encoder: EncoderClient())
    }

    /// `marks` are in points of the picture. They stay apart from it, except in the preview.
    @concurrent
    func write(_ entry: CaptureEntry, _ content: ImageContent, marks: MarkDocument?) async throws {
        let profile = content.picture.colorSpace.copyICCData() as Data?
        let image = try content.read { pixels in
            try PixelCore.png(pixels, colorProfile: profile, pixelsPerPoint: content.scale)
        }
        // A capture without a preview is better than none.
        var preview: Data?
        if let marks {
            if let finished = try? content.edited(with: marks) { preview = try? await exporter.preview(of: finished) }
        } else {
            preview = try? await exporter.preview(of: content)
        }
        try store.add(entry, image: image, marks: marks?.toJson(), preview: preview)
    }

    /// `preview` is the whole image in small.
    @concurrent
    func write(_ entry: CaptureEntry, longCapture png: Data, preview: Bitmap?) async throws {
        var small: Data?
        if let preview {
            let scale = entry.scale * Double(preview.width) / Double(entry.width)
            small = try? await exporter.preview(of: Self.beginning(of: preview, scale: scale))
        }
        try store.add(entry, image: png, marks: nil, preview: small)
    }

    /// All of a long image would be nothing but a thin line among others.
    private static func beginning(of picture: Bitmap, scale: CGFloat) -> ImageContent {
        let longest = max(1, min(picture.width, picture.height) * 3 / 2)
        let region = PixelRect(x: 0, y: 0, width: min(picture.width, longest), height: min(picture.height, longest))
        return ImageContent(picture: picture, region: region, scale: scale, origin: .zero, display: CGMainDisplayID())
    }

    /// Pixels. Every PNG has them at the same place, so nothing has to be decoded.
    static func size(ofPNG data: Data) -> (width: Int, height: Int)? {
        let header = [UInt8](data.prefix(24))
        guard header.count == 24, header.starts(with: [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
              header[12..<16].elementsEqual("IHDR".utf8) else { return nil }
        func number(at start: Int) -> Int { header[start..<start + 4].reduce(0) { $0 << 8 | Int($1) } }
        let width = number(at: 16), height = number(at: 20)
        return width > 0 && height > 0 ? (width: width, height: height) : nil
    }
}
