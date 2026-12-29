import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotCore
import ScreenshotKit
import Testing

/// Pixels with memory of their own, each of them `0xAARRGGBB` and premultiplied.
struct Pixels: Equatable {
    let width: Int
    let height: Int
    var values: [UInt32]

    init(width: Int, height: Int, _ color: (_ x: Int, _ y: Int) -> UInt32) {
        self.width = width
        self.height = height
        values = (0..<width * height).map { color($0 % width, $0 / width) }
    }

    init(_ image: PixelImage) {
        self.init(width: image.width, height: image.height) { x, y in
            image.data.load(fromByteOffset: y * image.stride + x * 4, as: UInt32.self)
        }
    }

    /// What the system reads from a file, in the colors of the file.
    init(file: Data) throws {
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        let space = try #require(image.colorSpace)
        let bitmap = try #require(Bitmap(width: image.width, height: image.height, colorSpace: space))
        let isDrawn = bitmap.write { bytes, stride in
            let context = CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: space, bitmapInfo: Bitmap.info.rawValue)
            context?.clear(CGRect(x: 0, y: 0, width: image.width, height: image.height))
            context?.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            return context != nil
        }
        #expect(isDrawn)
        self = bitmap.read { Pixels($0) }
    }

    subscript(x: Int, y: Int) -> UInt32 { values[y * width + x] }

    func rows(_ rows: Range<Int>) -> Pixels {
        Pixels(width: width, height: rows.count) { x, y in self[x, y + rows.lowerBound] }
    }

    func read<Result>(_ body: (PixelImage) throws -> Result) rethrows -> Result {
        try values.withUnsafeBytes {
            try body(PixelImage(data: $0.baseAddress!, width: width, height: height, stride: width * 4))
        }
    }

    /// The same in shared memory, as the app sends it.
    var surface: IOSurface {
        let bitmap = Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)!
        read { image in
            bitmap.write { bytes, stride in
                for row in 0..<height { memcpy(bytes + row * stride, image.data + row * image.stride, width * 4) }
            }
        }
        return bitmap.surface
    }

    /// The largest difference in any channel.
    func difference(to other: Pixels) -> Int {
        guard width == other.width, height == other.height else { return .max }
        return zip(values, other.values).map { largestDifference($0, $1) }.max() ?? 0
    }
}

func largestDifference(_ a: UInt32, _ b: UInt32) -> Int {
    [0, 8, 16, 24].map { shift in abs(Int(a >> shift & 0xFF) - Int(b >> shift & 0xFF)) }.max()!
}

let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
let displayP3 = CGColorSpace(name: CGColorSpace.displayP3)!
