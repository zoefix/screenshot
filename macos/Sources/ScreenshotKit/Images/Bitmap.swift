import Accelerate
import CoreVideo
import IOSurface
import ScreenshotCore

/// Pixels in shared memory: what the window server drew, never copied. BGRA, premultiplied.
public final class Bitmap: @unchecked Sendable {
    public let surface: IOSurface
    public let colorSpace: CGColorSpace

    /// How Core Graphics describes these pixels.
    public static let info = CGBitmapInfo(
        rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)

    public var width: Int { surface.width }
    public var height: Int { surface.height }
    public var size: CGSize { CGSize(width: width, height: height) }

    public init(surface: IOSurface, colorSpace: CGColorSpace) {
        self.surface = surface
        self.colorSpace = colorSpace
    }

    public convenience init?(width: Int, height: Int, colorSpace: CGColorSpace) {
        guard width > 0, height > 0, let surface = IOSurface(properties: [
            .width: width, .height: height, .bytesPerElement: 4, .pixelFormat: kCVPixelFormatType_32BGRA,
        ]) else { return nil }
        // What the window server goes by when a layer shows the surface.
        if let profile = colorSpace.copyPropertyList() {
            IOSurfaceSetValue(unsafeBitCast(surface, to: IOSurfaceRef.self), kIOSurfaceColorSpace, profile)
        }
        self.init(surface: surface, colorSpace: colorSpace)
    }

    /// A part of the picture, or all of it, in memory of its own. Nil when there is no memory or no such part.
    public func copy(_ region: PixelRect? = nil) -> Bitmap? {
        let area = clamped(region)
        guard let result = Bitmap(width: area.width, height: area.height, colorSpace: colorSpace) else { return nil }
        read(area) { source in
            result.write { bytes, stride in
                for row in 0..<source.height { memcpy(bytes + row * stride, source.data + row * source.stride, source.width * 4) }
            }
        }
        return result
    }

    /// Turned clockwise by quarters, then flipped left to right. The picture itself when there is nothing to do.
    public func turned(quarters: Int, flipped: Bool) -> Bitmap? {
        let quarters = ((quarters % 4) + 4) % 4, isSideways = quarters % 2 == 1
        let turned = quarters == 0 ? self : transformed(width: isSideways ? height : width, height: isSideways ? width : height) { input, output in
            // vImage counts counterclockwise.
            vImageRotate90_ARGB8888(&input, &output, UInt8(4 - quarters), [0, 0, 0, 0], vImage_Flags(kvImageNoFlags))
        }
        guard flipped, let turned else { return turned }
        return turned.transformed(width: turned.width, height: turned.height) { input, output in
            vImageHorizontalReflect_ARGB8888(&input, &output, vImage_Flags(kvImageNoFlags))
        }
    }

    /// A softened copy, for something to stand in front of it.
    public func blurred(radius: Int) -> Bitmap? {
        let kernel = UInt32(radius * 2 + 1)
        return transformed(width: width, height: height) { input, output in
            vImageTentConvolve_ARGB8888(&input, &output, nil, 0, 0, kernel, kernel, nil, vImage_Flags(kvImageEdgeExtend))
        }
    }

    private func transformed(
        width: Int, height: Int, _ work: (inout vImage_Buffer, inout vImage_Buffer) -> vImage_Error
    ) -> Bitmap? {
        guard let result = Bitmap(width: width, height: height, colorSpace: colorSpace) else { return nil }
        let status = read { source in
            result.write { bytes, stride in
                var input = vImage_Buffer(
                    data: UnsafeMutableRawPointer(mutating: source.data), height: vImagePixelCount(source.height),
                    width: vImagePixelCount(source.width), rowBytes: source.stride)
                var output = vImage_Buffer(
                    data: bytes, height: vImagePixelCount(height), width: vImagePixelCount(width), rowBytes: stride)
                return work(&input, &output)
            }
        }
        return status == kvImageNoError ? result : nil
    }

    /// A copy for interfaces that take nothing else.
    public func image() -> CGImage? {
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        return CGContext(
            data: surface.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: surface.bytesPerRow, space: colorSpace,
            bitmapInfo: Bitmap.info.rawValue)?.makeImage()
    }

    /// The pixels stay valid only inside `body`.
    public func read<Result>(_ region: PixelRect? = nil, _ body: (PixelImage) throws -> Result) rethrows -> Result {
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let area = clamped(region)
        let start = surface.baseAddress + area.y * surface.bytesPerRow + area.x * 4
        return try body(PixelImage(data: start, width: area.width, height: area.height, stride: surface.bytesPerRow))
    }

    public func write<Result>(_ body: (UnsafeMutableRawPointer, _ stride: Int) throws -> Result) rethrows -> Result {
        surface.lock(options: [], seed: nil)
        defer { surface.unlock(options: [], seed: nil) }
        return try body(surface.baseAddress, surface.bytesPerRow)
    }

    /// Red, green and blue of one pixel in sRGB, as designers expect to read them.
    public func color(x: Int, y: Int) -> (red: UInt8, green: UInt8, blue: UInt8)? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        let raw = read(PixelRect(x: x, y: y, width: 1, height: 1)) { pixel in
            let bytes = pixel.data.assumingMemoryBound(to: UInt8.self)
            return [CGFloat(bytes[2]) / 255, CGFloat(bytes[1]) / 255, CGFloat(bytes[0]) / 255, 1]
        }
        guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB), let color = CGColor(colorSpace: colorSpace, components: raw),
              let parts = color.converted(to: sRGB, intent: .relativeColorimetric, options: nil)?.components, parts.count >= 3
        else { return nil }
        func byte(_ value: CGFloat) -> UInt8 { UInt8((min(max(value, 0), 1) * 255).rounded()) }
        return (byte(parts[0]), byte(parts[1]), byte(parts[2]))
    }

    private func clamped(_ region: PixelRect?) -> PixelRect {
        guard let region else { return PixelRect(x: 0, y: 0, width: width, height: height) }
        let x = min(max(region.x, 0), width - 1), y = min(max(region.y, 0), height - 1)
        return PixelRect(x: x, y: y, width: min(max(region.width, 1), width - x), height: min(max(region.height, 1), height - y))
    }
}
