import Accelerate
import Canvas
import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// The part of a picture that becomes an image, still in the memory it was captured into.
public struct ImageContent: Sendable {
    public var picture: Bitmap
    /// The region once more, with everything in it that is brighter than white, if there is anything like that and somebody wants it.
    public var light: BrightPicture?
    public var region: PixelRect
    public var scale: CGFloat
    /// Where the region begins on the desktop, in points.
    public var origin: CGPoint
    /// A window on its own: its transparent corners must not be cut again.
    public var isShaped = false
    public var display: CGDirectDisplayID

    public init(
        picture: Bitmap, light: BrightPicture? = nil, region: PixelRect, scale: CGFloat, origin: CGPoint, isShaped: Bool = false,
        display: CGDirectDisplayID
    ) {
        self.picture = picture
        self.light = light
        self.region = region
        self.scale = scale
        self.origin = origin
        self.isShaped = isShaped
        self.display = display
    }

    public var size: CGSize { CGSize(width: CGFloat(region.width) / scale, height: CGFloat(region.height) / scale) }

    public func read<Result>(_ body: (PixelImage) throws -> Result) rethrows -> Result { try picture.read(region, body) }

    /// Whether there is nothing at its edges, as in an image with a shadow around it.
    public var hasMargin: Bool {
        guard region.width > 2, region.height > 2 else { return false }
        let right = region.x + region.width - 1, bottom = region.y + region.height - 1
        let middle = (x: region.x + region.width / 2, y: region.y + region.height / 2)
        return [(middle.x, region.y), (middle.x, bottom), (region.x, middle.y), (right, middle.y)].allSatisfy { x, y in
            picture.read(PixelRect(x: x, y: y, width: 1, height: 1)) { $0.data.load(fromByteOffset: 3, as: UInt8.self) } < 128
        }
    }

    /// The region alone, in memory of its own, so that the picture it came from can go.
    public func cut() throws -> ImageContent {
        guard let result = picture.copy(region) else { throw ExportError.memory }
        var content = self
        content.picture = result
        content.region = PixelRect(x: 0, y: 0, width: result.width, height: result.height)
        return content
    }

    /// With marks painted into it for good.
    public func flattened(_ marks: MarkDocument) throws -> ImageContent {
        let result = try MarkPainter.flatten(marks, onto: picture, region: region, origin: origin, scale: scale)
        var content = self
        content.picture = result
        content.region = PixelRect(x: 0, y: 0, width: result.width, height: result.height)
        content.light = light(under: marks, content)
        return content
    }

    /// What is left of the light after something was drawn. Nothing may shine through where it covers anything, and least of all where that
    /// is what it is for.
    private func light(under marks: MarkDocument, _ finished: ImageContent) -> BrightPicture? {
        guard let light, !marks.marks().contains(where: { $0.level == .redaction }) else { return nil }
        return read { before in finished.read { after in light.without(changesFrom: before, to: after) } }
    }

    /// Converted to another color space, or itself when there is nothing to convert.
    public func converted(to target: CGColorSpace) throws -> ImageContent {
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
    public func reduced() throws -> ImageContent {
        guard scale > 1 else { return self }
        var content = try shrunk(by: 1 / scale)
        content.scale = 1
        return content
    }

    /// The same image with fewer pixels, `factor` times as many in each direction.
    public func shrunk(by factor: CGFloat) throws -> ImageContent {
        guard factor < 1 else { return self }
        let width = max(1, Int((CGFloat(region.width) * factor).rounded())), height = max(1, Int((CGFloat(region.height) * factor).rounded()))
        return try replaced(width: width, height: height, scale: scale * factor, colorSpace: picture.colorSpace, Self.scale)
    }

    /// The first part of a long image, half as long again as it is wide. All of it would be nothing but a thin line
    /// among others.
    public var beginning: ImageContent {
        let longest = max(1, min(region.width, region.height) * 3 / 2)
        var content = self
        content.region = PixelRect(x: region.x, y: region.y, width: min(region.width, longest), height: min(region.height, longest))
        content.light = nil
        return content
    }

    /// A small copy for the thumbnail.
    public func preview(fitting limit: CGSize) -> Bitmap? {
        let factor = min(limit.width / CGFloat(region.width), limit.height / CGFloat(region.height), 1)
        // A picture of its own even when nothing has to shrink: the large one goes away.
        return try? factor < 1 ? shrunk(by: factor).picture : cut().picture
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

    private static func format(_ space: CGColorSpace) -> vImage_CGImageFormat? {
        vImage_CGImageFormat(bitsPerComponent: 8, bitsPerPixel: 32, colorSpace: space, bitmapInfo: Bitmap.info)
    }

    private func replaced(
        width: Int, height: Int, scale: CGFloat, colorSpace: CGColorSpace,
        _ work: (inout vImage_Buffer, inout vImage_Buffer) -> vImage_Error
    ) throws -> ImageContent {
        guard let result = Bitmap(width: width, height: height, colorSpace: colorSpace) else { throw ExportError.memory }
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
            picture: result, light: light, region: PixelRect(x: 0, y: 0, width: width, height: height), scale: scale, origin: origin,
            isShaped: isShaped, display: display)
    }
}

public enum ExportError: Error, Equatable {
    case nothingSelected, colors, memory, unreadable
    case encoder(String)
    /// The service has ended without an answer.
    case serviceLost
    /// The service has shown no sign of life for a while, and was ended.
    case serviceHangs
}
