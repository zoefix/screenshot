import Accelerate
import CoreGraphics
import ImageIO
import IOSurface
import ScreenshotCore
import UniformTypeIdentifiers

/// A small copy of the picture for a model, which only has to see what the texts are about: their places and their letters come
/// from this Mac.
struct ModelPicture: Sendable {
    private static let longestSide = 2048.0
    /// Pixels per point. Small letters can still be read, and it costs a third of the picture of a sharp display.
    private static let sharpest = 1.25
    private static let quality = 0.8
    /// Scaling mixes every pixel with those around it. Beyond this many there is nothing left of what is covered.
    private static let margin = 4.0

    /// Shows nothing, and only finds out whether a model takes pictures at all.
    static let blank: ModelPicture? = {
        let side = 64
        return encode([UInt8](repeating: 0xE0, count: side * side * 4), width: side, height: side).map(ModelPicture.init)
    }()

    let image: TranslationImage

    private init(_ data: Data) { image = TranslationImage(base64: data.base64EncodedString(), mediaType: "image/jpeg") }

    /// Puts solid boxes over the places in `covered`, which are in pixels of the region. Nil when there is no memory.
    init?(_ surface: IOSurface, region: PixelRect, scale: Double, covering covered: [CGRect]) {
        let factor = min(1, Self.sharpest / scale, Self.longestSide / Double(max(region.width, region.height)))
        let width = max(1, Int((Double(region.width) * factor).rounded())), height = max(1, Int((Double(region.height) * factor).rounded()))
        let stride = width * 4
        var pixels = [UInt8](repeating: 0, count: stride * height)
        let isScaled = pixels.withUnsafeMutableBytes { target in
            surface.lock(options: .readOnly, seed: nil)
            defer { surface.unlock(options: .readOnly, seed: nil) }
            var input = vImage_Buffer(
                data: surface.baseAddress + region.y * surface.bytesPerRow + region.x * 4, height: vImagePixelCount(region.height),
                width: vImagePixelCount(region.width), rowBytes: surface.bytesPerRow)
            var output = vImage_Buffer(
                data: target.baseAddress, height: vImagePixelCount(height), width: vImagePixelCount(width), rowBytes: stride)
            return vImageScale_ARGB8888(&input, &output, nil, vImage_Flags(kvImageHighQualityResampling)) == kvImageNoError
        }
        guard isScaled else { return nil }
        let bounds = CGRect(x: 0, y: 0, width: width, height: height)
        for place in covered {
            let scaled = place.applying(CGAffineTransform(scaleX: factor, y: factor))
            let box = scaled.insetBy(dx: -Self.margin, dy: -Self.margin).integral.intersection(bounds)
            guard !box.isEmpty else { continue }
            for row in Int(box.minY)..<Int(box.maxY) {
                pixels.replaceSubrange(
                    row * stride + Int(box.minX) * 4..<row * stride + Int(box.maxX) * 4, with: repeatElement(0x60, count: Int(box.width) * 4))
            }
        }
        guard let data = Self.encode(pixels, width: width, height: height) else { return nil }
        self.init(data)
    }

    /// Without transparency, and without anything about where it comes from.
    private static func encode(_ pixels: [UInt8], width: Int, height: Int) -> Data? {
        let data = NSMutableData()
        guard let provider = CGDataProvider(data: Data(pixels) as CFData), let space = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = CGImage(
                width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4, space: space,
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
                provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
              let target = CGImageDestinationCreateWithData(data, UTType.jpeg.identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(target, picture, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        return CGImageDestinationFinalize(target) ? data as Data : nil
    }
}
