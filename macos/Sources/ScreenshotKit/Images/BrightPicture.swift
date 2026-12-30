import CoreGraphics
import CoreVideo
import IOSurface
import ScreenshotCore

/// The same part of the screen as another picture has, with everything in it that is brighter than white. Red, green, blue and
/// opacity as half floats in extended sRGB, where 1 is white.
public final class BrightPicture: @unchecked Sendable {
    public static var colorSpaceName: CFString { CGColorSpace.extendedSRGB }
    public static let pixelFormat = kCVPixelFormatType_64RGBAHalf

    private static let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue | CGBitmapInfo.byteOrder16Little.rawValue
    private static let bytesPerPixel = 8
    /// Half floats that are not negative are in the same order as their bits: a little brighter than white, and the largest there is.
    private static let visible: UInt16 = 0x3C40, largest: UInt16 = 0x7BFF
    /// All four parts of a white pixel.
    private static let white: UInt64 = 0x3C00_3C00_3C00_3C00

    public let surface: IOSurface

    public var width: Int { surface.width }
    public var height: Int { surface.height }

    private init?(width: Int, height: Int) {
        guard width > 0, height > 0, let surface = IOSurface(properties: [
            .width: width, .height: height, .bytesPerElement: Self.bytesPerPixel, .pixelFormat: Self.pixelFormat,
        ]) else { return nil }
        self.surface = surface
    }

    /// A part of a picture of the screen. Nil when nothing in it is brighter than white, and that is nearly always so.
    public convenience init?(_ image: CGImage, region: PixelRect) {
        self.init(width: region.width, height: region.height)
        surface.lock(options: [], seed: nil)
        defer { surface.unlock(options: [], seed: nil) }
        guard let space = CGColorSpace(name: Self.colorSpaceName), let context = CGContext(
            data: surface.baseAddress, width: region.width, height: region.height, bitsPerComponent: 16, bytesPerRow: surface.bytesPerRow, space: space,
            bitmapInfo: Self.info) else { return nil }
        context.interpolationQuality = .none
        context.setBlendMode(.copy)
        // The region counts from the top, and Core Graphics from the bottom.
        context.draw(image, in: CGRect(x: -region.x, y: region.y + region.height - image.height, width: image.width, height: image.height))
        context.flush()
        guard Self.hasLight(surface) else { return nil }
    }

    /// The same, but no brighter than white wherever two pictures differ: the one that belongs to this, and what was made of it. Nil when they
    /// cannot be compared.
    public func without(changesFrom before: PixelImage, to after: PixelImage) -> BrightPicture? {
        guard [before, after].allSatisfy({ $0.width == width && $0.height == height }), let result = BrightPicture(width: width, height: height) else { return nil }
        let own = surface, other = result.surface
        own.lock(options: .readOnly, seed: nil)
        other.lock(options: [], seed: nil)
        defer {
            other.unlock(options: [], seed: nil)
            own.unlock(options: .readOnly, seed: nil)
        }
        for y in 0..<height {
            let row = other.baseAddress + y * other.bytesPerRow
            memcpy(row, own.baseAddress + y * own.bytesPerRow, width * Self.bytesPerPixel)
            let old = before.data + y * before.stride, new = after.data + y * after.stride
            guard memcmp(old, new, width * 4) != 0 else { continue }
            let pixels = row.assumingMemoryBound(to: UInt64.self)
            for x in 0..<width where old.loadUnaligned(fromByteOffset: x * 4, as: UInt32.self) != new.loadUnaligned(fromByteOffset: x * 4, as: UInt32.self) {
                pixels[x] = Self.white
            }
        }
        return result
    }

    /// A few pixels may be bright by chance.
    private static func hasLight(_ surface: IOSurface) -> Bool {
        let count = surface.width * 4
        var found = 0
        for y in 0..<surface.height {
            let row = surface.baseAddress + y * surface.bytesPerRow
            for x in stride(from: 0, to: count - 7, by: 8) {
                let parts = row.loadUnaligned(fromByteOffset: x * 2, as: SIMD8<UInt16>.self)
                if any((parts .> visible) .& (parts .<= largest)) { found += 1 }
            }
            if found >= 8 { return true }
        }
        return false
    }
}
