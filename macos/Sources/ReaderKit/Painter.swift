import CoreGraphics
import CoreVideo
import IOSurface
import ScreenshotKit

/// Draws the pictures for Vision. They are opaque: text on a transparent window would be lost on black otherwise.
struct Painter: Sendable {
    let job: CheckedJob

    func picture(of tile: Tile) throws -> CVPixelBuffer {
        let attributes = [kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any]()] as CFDictionary
        var created: CVPixelBuffer?
        CVPixelBufferCreate(nil, tile.width, tile.height, kCVPixelFormatType_32BGRA, attributes, &created)
        guard let picture = created, CVPixelBufferLockBaseAddress(picture, []) == kCVReturnSuccess else {
            throw ReaderError.failed
        }
        defer { CVPixelBufferUnlockBaseAddress(picture, []) }
        guard let context = CGContext(
            data: CVPixelBufferGetBaseAddress(picture), width: tile.width, height: tile.height, bitsPerComponent: 8,
            bytesPerRow: CVPixelBufferGetBytesPerRow(picture), space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: Bitmap.info.rawValue)
        else { throw ReaderError.failed }

        guard job.surface.lock(options: .readOnly, seed: nil) == KERN_SUCCESS else { throw ReaderError.failed }
        defer { job.surface.unlock(options: .readOnly, seed: nil) }
        fillGround(of: context, size: CGSize(width: tile.width, height: tile.height))
        try draw(tile, in: context)
        return picture
    }

    /// The corner of the region has the color of the background more often than not, so nothing stands out around it.
    private func fillGround(of context: CGContext, size: CGSize) {
        let start = job.region.y * job.surface.bytesPerRow + job.region.x * 4
        let corner = (job.surface.baseAddress + start).assumingMemoryBound(to: UInt8.self)
        // White shows through where the corner is transparent.
        let white = 255 - CGFloat(corner[3])
        context.setFillColor(
            red: (CGFloat(corner[2]) + white) / 255, green: (CGFloat(corner[1]) + white) / 255,
            blue: (CGFloat(corner[0]) + white) / 255, alpha: 1)
        context.fill(CGRect(origin: .zero, size: size))
    }

    private func draw(_ tile: Tile, in context: CGContext) throws {
        let surface = job.surface, region = job.region
        // Whole pixels, although the part of a picture that is made larger may begin between two of them.
        let left = Int(tile.area.minX), right = min(Int(tile.area.maxX.rounded(.up)), region.width)
        let top = Int(tile.area.minY), bottom = min(Int(tile.area.maxY.rounded(.up)), region.height)
        let start = (region.y + top) * surface.bytesPerRow + (region.x + left) * 4
        let length = min((bottom - top) * surface.bytesPerRow, surface.allocationSize - start)
        guard let pixels = CGDataProvider(
            dataInfo: nil, data: surface.baseAddress + start, size: length, releaseData: { _, _, _ in }),
              let part = CGImage(
                width: right - left, height: bottom - top, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: surface.bytesPerRow, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: Bitmap.info,
                provider: pixels, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { throw ReaderError.failed }

        let width = CGFloat(right - left) * tile.zoom, height = CGFloat(bottom - top) * tile.zoom
        let x = tile.inset.x + (CGFloat(left) - tile.area.minX) * tile.zoom
        let y = tile.inset.y + (CGFloat(top) - tile.area.minY) * tile.zoom
        context.interpolationQuality = tile.zoom == 1 ? .none : .high
        // Core Graphics counts from the bottom.
        context.draw(part, in: CGRect(x: x, y: CGFloat(tile.height) - y - height, width: width, height: height))
        context.flush()
    }
}
