import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import Testing

/// Pixels with memory of their own. Colors are blue, green, red and alpha, premultiplied.
struct Bitmap: Equatable {
    let width: Int
    let height: Int
    var bytes: [UInt8]

    init(width: Int, height: Int, color: [UInt8] = [0, 0, 0, 0]) {
        self.width = width
        self.height = height
        bytes = (0..<width * height).flatMap { _ in color }
    }

    subscript(x: Int, y: Int) -> [UInt8] {
        let start = (y * width + x) * 4
        return Array(bytes[start..<start + 4])
    }

    mutating func fill(_ rect: PixelRect, _ color: [UInt8]) {
        for y in rect.y..<rect.y + rect.height {
            for x in rect.x..<rect.x + rect.width {
                let start = (y * width + x) * 4
                bytes.replaceSubrange(start..<start + 4, with: color)
            }
        }
    }

    func read<Result>(_ body: (PixelImage) throws -> Result) rethrows -> Result {
        try bytes.withUnsafeBytes { bytes in
            try body(PixelImage(data: bytes.baseAddress!, width: width, height: height, stride: width * 4))
        }
    }

    /// The finished image.
    func rendered(_ look: Look) throws -> Bitmap {
        let size = try PixelCore.size(contentWidth: width, contentHeight: height, look: look)
        var result = Bitmap(width: size.width, height: size.height, color: [9, 9, 9, 9])
        try read { image in
            try result.bytes.withUnsafeMutableBytes { bytes in
                try PixelCore.render(
                    image, look: look, into: bytes.baseAddress!, width: size.width, height: size.height,
                    stride: size.width * 4)
            }
        }
        return result
    }

    /// The largest difference in any channel.
    func difference(to other: Bitmap) -> Int {
        guard width == other.width, height == other.height else { return .max }
        return zip(bytes, other.bytes).map { abs(Int($0) - Int($1)) }.max() ?? 0
    }
}

/// What the system reads from an image file.
struct DecodedImage {
    let properties: [CFString: Any]
    let hasAlpha: Bool
    /// In the color space of the file.
    let bitmap: Bitmap

    init(_ file: Data) throws {
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        properties = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        hasAlpha = ![.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)

        let space = try #require(image.colorSpace)
        var bitmap = Bitmap(width: image.width, height: image.height)
        try bitmap.bytes.withUnsafeMutableBytes { bytes in
            let context = try #require(CGContext(
                data: bytes.baseAddress, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: image.width * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue))
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        }
        self.bitmap = bitmap
    }
}
