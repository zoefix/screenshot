import Canvas
import CoreGraphics
import Export
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit

/// A finished image with no more pixels than there is room for.
nonisolated struct HistoryPicture: Sendable {
    /// What the finished image of a capture measures. Finding out takes no pixels, only the marks.
    struct Plan: Sendable {
        let marks: MarkDocument
        /// Of the image without the look around it, in points.
        let content: CGSize
        /// With the look around it, in points.
        let size: CGSize

        init(_ entry: CaptureEntry, in store: CaptureStore, _ look: OutputLook) {
            marks = StoredCapture.marks(of: entry, in: store)
            let crop = marks.frame()?.crop.rect.size ?? CGSize(width: 1, height: 1), padding = look.padding
            content = CGSize(width: max(crop.width, 1), height: max(crop.height, 1))
            size = CGSize(
                width: content.width + padding.left + padding.right,
                height: content.height + padding.top + padding.bottom)
        }

        /// Where the image without the look around it lies, in points.
        func place(_ look: OutputLook) -> CGRect {
            CGRect(origin: CGPoint(x: look.padding.left, y: look.padding.top), size: content)
        }

        func cornerRadius(_ entry: CaptureEntry, _ look: OutputLook) -> CGFloat {
            entry.isShaped ? OutputLook.systemCornerRadius : look.cornerRadius(forContent: content)
        }

        /// Of the image without the look around it, at its full size.
        func pixels(_ entry: CaptureEntry) -> CGSize {
            let scale = CGFloat(entry.scale)
            return CGSize(width: (content.width * scale).rounded(), height: (content.height * scale).rounded())
        }
    }

    /// A graphics card takes no picture with a side much longer than this one.
    private static let longestSide: CGFloat = 16_000
    private static let mostPixels: CGFloat = 16_000_000

    let image: CGImage
    /// At its full size, in points.
    let size: CGSize
    /// The image without the look around it, in the same points.
    let place: CGRect
    let cornerRadius: CGFloat
    /// Of the image without the look around it, at its full size.
    let pixels: CGSize

    // MARK: Large

    /// `room` is in pixels. Of a long image only the short side has to fit in.
    @concurrent
    static func load(
        _ entry: CaptureEntry, in store: CaptureStore, _ settings: ExportSettings, room: CGSize
    ) async throws -> HistoryPicture {
        let plan = Plan(entry, in: store, settings.look), scale = CGFloat(entry.scale)
        let whole = CGSize(width: plan.size.width * scale, height: plan.size.height * scale)
        let factor = factor(for: whole, in: room, isLong: entry.kind == .long)
        let edited = try original(of: entry, in: store, smaller: factor).edited(with: plan.marks)
        let exporter = ImageExporter(settings: settings, encoder: LocalEncoder())
        let png = try await exporter.png(exporter.prepare(edited))
        try Task.checkCancellation()
        let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
        guard let source = CGImageSourceCreateWithData(png as CFData, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, options) else { throw ExportError.unreadable }
        return HistoryPicture(
            image: image, size: plan.size, place: plan.place(settings.look), cornerRadius: plan.cornerRadius(entry, settings.look),
            pixels: plan.pixels(entry))
    }

    /// How many times as many pixels in each direction are enough.
    static func factor(for pixels: CGSize, in room: CGSize, isLong: Bool) -> CGFloat {
        let across = room.width / pixels.width, down = room.height / pixels.height
        let fitting = isLong ? max(across, down) : min(across, down)
        let most = (mostPixels / (pixels.width * pixels.height)).squareRoot()
        return min(1, fitting, longestSide / max(pixels.width, pixels.height), most)
    }

    private static func original(
        of entry: CaptureEntry, in store: CaptureStore, smaller factor: CGFloat
    ) throws -> ImageContent {
        let file = store.image(of: entry.id)
        // For a little it would not be worth it.
        guard factor < 0.8 else { return try StoredImage.load(file, scale: entry.scale, isShaped: entry.isShaped) }
        let side = Int((CGFloat(max(entry.width, entry.height)) * factor).rounded(.up))
        guard let image = read(file, side: side), let space = image.colorSpace, space.model == .rgb,
              let bitmap = Bitmap(width: image.width, height: image.height, colorSpace: space)
        else { throw ExportError.unreadable }
        try bitmap.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: space, bitmapInfo: Bitmap.info.rawValue) else { throw ExportError.memory }
            context.setBlendMode(.copy)
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            context.flush()
        }
        return ImageContent(
            picture: bitmap, region: PixelRect(x: 0, y: 0, width: bitmap.width, height: bitmap.height),
            scale: CGFloat(entry.scale) * CGFloat(bitmap.width) / CGFloat(entry.width), origin: .zero,
            isShaped: entry.isShaped, display: CGMainDisplayID())
    }

    // MARK: Small

    /// What was stored to be shown in small, for the moment until the large picture is ready. Of a long image that is
    /// only the beginning, so there is none.
    @concurrent
    static func preview(
        of entry: CaptureEntry, in store: CaptureStore, _ settings: ExportSettings
    ) async -> HistoryPicture? {
        guard entry.kind != .long, let file = store.preview(of: entry.id), let image = read(file, side: 640)
        else { return nil }
        let plan = Plan(entry, in: store, settings.look)
        // The look may be another one than at that time, and the picture must not be stretched because of it.
        let height = plan.size.width * CGFloat(image.height) / CGFloat(image.width)
        return HistoryPicture(
            image: image, size: CGSize(width: plan.size.width, height: height), place: plan.place(settings.look),
            cornerRadius: plan.cornerRadius(entry, settings.look), pixels: plan.pixels(entry))
    }

    /// Decodes at once and not when the picture is drawn, which would be on the main thread.
    static func read(_ file: URL, side: Int) -> CGImage? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: max(1, side),
        ]
        guard let source = CGImageSourceCreateWithURL(file as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary)
        else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}
