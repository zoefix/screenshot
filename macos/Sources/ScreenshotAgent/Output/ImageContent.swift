import Accelerate
import CoreGraphics
import ScreenshotCore

/// The part of a picture that becomes an image, still in the memory it was captured into.
nonisolated struct ImageContent: Sendable {
    var picture: Picture
    var region: PixelRect
    var scale: CGFloat
    /// A window on its own: its transparent corners must not be cut again.
    var isShaped = false
    var display: CGDirectDisplayID

    var size: CGSize { CGSize(width: CGFloat(region.width) / scale, height: CGFloat(region.height) / scale) }

    func read<Result>(_ body: (PixelImage) throws -> Result) rethrows -> Result { try picture.read(region, body) }

    /// Converted to another color space, or itself when there is nothing to convert.
    func converted(to target: CGColorSpace) throws -> ImageContent {
        guard !CFEqual(picture.colorSpace, target) else { return self }
        guard var source = Self.format(picture.colorSpace), var destination = Self.format(target) else { throw ExportError.colors }
        var status = kvImageNoError
        guard let converter = vImageConverter_CreateWithCGImageFormat(&source, &destination, nil, vImage_Flags(kvImageNoFlags), &status)?
            .takeRetainedValue(), status == kvImageNoError else { throw ExportError.colors }
        return try replaced(width: region.width, height: region.height, scale: scale, colorSpace: target) { input, output in
            vImageConvert_AnyToAny(converter, &input, &output, nil, vImage_Flags(kvImageNoFlags))
        }
    }

    /// One pixel per point.
    func reduced() throws -> ImageContent {
        guard scale > 1 else { return self }
        let width = max(1, Int((CGFloat(region.width) / scale).rounded())), height = max(1, Int((CGFloat(region.height) / scale).rounded()))
        return try replaced(width: width, height: height, scale: 1, colorSpace: picture.colorSpace, Self.scale)
    }

    /// A small copy for the thumbnail.
    func preview(fitting limit: CGSize) -> Picture? {
        let factor = min(limit.width / CGFloat(region.width), limit.height / CGFloat(region.height), 1)
        let width = max(1, Int(CGFloat(region.width) * factor)), height = max(1, Int(CGFloat(region.height) * factor))
        return try? replaced(width: width, height: height, scale: scale * factor, colorSpace: picture.colorSpace, Self.scale).picture
    }

    private static func scale(_ input: inout vImage_Buffer, _ output: inout vImage_Buffer) -> vImage_Error {
        let flags = vImage_Flags(kvImageHighQualityResampling | kvImageEdgeExtend)
        let size = vImageScale_ARGB8888(&input, &output, nil, flags | vImage_Flags(kvImageGetTempBufferSize))
        guard size >= 0 else { return size }
        // Megabytes that malloc would keep for next time, and this app may not be needed again for hours.
        let room = mmap(nil, max(size, 1), PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0)
        guard let room, room != MAP_FAILED else { return kvImageMemoryAllocationError }
        defer { munmap(room, max(size, 1)) }
        return vImageScale_ARGB8888(&input, &output, room, flags)
    }

    static let bitmapInfo = CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)

    private static func format(_ space: CGColorSpace) -> vImage_CGImageFormat? {
        vImage_CGImageFormat(bitsPerComponent: 8, bitsPerPixel: 32, colorSpace: space, bitmapInfo: bitmapInfo)
    }

    private func replaced(
        width: Int, height: Int, scale: CGFloat, colorSpace: CGColorSpace,
        _ work: (inout vImage_Buffer, inout vImage_Buffer) -> vImage_Error
    ) throws -> ImageContent {
        guard let result = Picture(width: width, height: height, colorSpace: colorSpace) else { throw ExportError.memory }
        let status = read { pixels in
            result.write { bytes, stride in
                var input = vImage_Buffer(
                    data: UnsafeMutableRawPointer(mutating: pixels.data), height: vImagePixelCount(pixels.height),
                    width: vImagePixelCount(pixels.width), rowBytes: pixels.stride)
                var output = vImage_Buffer(data: bytes, height: vImagePixelCount(height), width: vImagePixelCount(width), rowBytes: stride)
                return work(&input, &output)
            }
        }
        guard status == kvImageNoError else { throw ExportError.memory }
        return ImageContent(
            picture: result, region: PixelRect(x: 0, y: 0, width: width, height: height), scale: scale, isShaped: isShaped, display: display)
    }
}

nonisolated enum ExportError: Error, Equatable {
    case nothingSelected, colors, memory
    case encoder(String)
}
