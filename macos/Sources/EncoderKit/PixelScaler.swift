import Accelerate
import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// Smaller copies of large images. Works its way through in small steps, because the image may not fit into memory.
enum PixelScaler {
    /// Rows around a strip that have an influence on it.
    private static let margin = 8

    /// Samples for each pixel of a preview, in each direction.
    private static let samples = 4

    /// Each pixel stands for `factor` of them in both directions. Made in strips of about `portion` pixels.
    static func reduced(_ image: PixelImage, by factor: Double, portion: Int = 1 << 20) throws -> PixelFile {
        let width = max(1, Int((Double(image.width) / factor).rounded()))
        let height = max(1, Int((Double(image.height) / factor).rounded()))
        let result = try PixelFile(width: width, height: height)
        let rows = max(1, portion / width)
        for first in stride(from: 0, to: height, by: rows) {
            let end = min(first + rows, height)
            let begin = max(first - margin, 0), limit = min(end + margin, height)
            // The same place in the image, whose last row may be half a pixel.
            let top = min(Int((Double(begin) * factor).rounded()), image.height - 1)
            let bottom = min(max(Int((Double(limit) * factor).rounded()), top + 1), image.height)
            let part = PixelImage(
                data: image.data + top * image.stride, width: image.width, height: bottom - top, stride: image.stride)
            let strip = try scaled(part, width: width, height: limit - begin)
            strip.withUnsafeBytes { bytes in
                _ = memcpy(
                    result.bytes + first * result.stride, bytes.baseAddress! + (first - begin) * result.stride,
                    (end - first) * result.stride)
            }
        }
        return result
    }

    private static func scaled(_ image: PixelImage, width: Int, height: Int) throws -> [UInt8] {
        var result = [UInt8](repeating: 0, count: width * height * 4)
        let status = result.withUnsafeMutableBytes { bytes in
            var input = vImage_Buffer(
                data: UnsafeMutableRawPointer(mutating: image.data), height: vImagePixelCount(image.height),
                width: vImagePixelCount(image.width), rowBytes: image.stride)
            var output = vImage_Buffer(
                data: bytes.baseAddress, height: vImagePixelCount(height), width: vImagePixelCount(width),
                rowBytes: width * 4)
            let flags = vImage_Flags(kvImageHighQualityResampling | kvImageEdgeExtend)
            return vImageScale_ARGB8888(&input, &output, nil, flags)
        }
        guard status == kvImageNoError else { throw EncoderError.failed }
        return result
    }

    /// A copy that fits into `size`, made from a few samples for each of its pixels, so that most of a long image is
    /// never read. Never larger than the image.
    static func preview(of image: PixelImage, fitting size: CGSize) throws -> Bitmap {
        let factor = min(Double(size.width) / Double(image.width), Double(size.height) / Double(image.height), 1)
        // Not a number, or nothing to see.
        guard factor > 0 else { throw EncoderError.badInput }
        let width = max(1, Int(Double(image.width) * factor)), height = max(1, Int(Double(image.height) * factor))
        guard PixelLimits.allow(width: width, height: height), let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
              let result = Bitmap(width: width, height: height, colorSpace: sRGB)
        else { throw EncoderError.failed }
        let columns = places(image.width, for: width).map { $0 * 4 }
        let rows = places(image.height, for: height).map { $0 * image.stride }
        let count = UInt32(samples * samples), half = count / 2
        result.write { bytes, stride in
            for y in 0..<height {
                let target = (bytes + y * stride).assumingMemoryBound(to: SIMD4<UInt8>.self)
                for x in 0..<width {
                    var sum = SIMD4<UInt32>.zero
                    for row in rows[y * samples..<(y + 1) * samples] {
                        for column in columns[x * samples..<(x + 1) * samples] {
                            let pixel = (image.data + row + column).load(as: SIMD4<UInt8>.self)
                            sum &+= SIMD4<UInt32>(truncatingIfNeeded: pixel)
                        }
                    }
                    let average: SIMD4<UInt32> = (sum &+ half) / count
                    target[x] = SIMD4<UInt8>(truncatingIfNeeded: average)
                }
            }
        }
        return result
    }

    /// Where to look for each of `count` parts of a length, evenly spread.
    private static func places(_ length: Int, for count: Int) -> [Int] {
        let distance = Double(length) / Double(count * samples)
        return (0..<count * samples).map { min(Int((Double($0) + 0.5) * distance), length - 1) }
    }
}
