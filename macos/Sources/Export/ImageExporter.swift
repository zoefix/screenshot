import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Writes formats other than PNG. The app uses the encoder service, checks an encoder in their own process.
public protocol ImageEncoding: Sendable {
    func encode(_ picture: Bitmap, job: EncodeJob) async throws -> Data
    func convert(_ image: Data, job: EncodeJob) async throws -> Data
}

/// Turns content into a finished file. Large buffers live only as long as the calls.
public struct ImageExporter: Sendable {
    public let settings: ExportSettings
    public let encoder: any ImageEncoding

    public init(settings: ExportSettings, encoder: any ImageEncoding) {
        self.settings = settings
        self.encoder = encoder
    }

    /// Conversions every format needs.
    public func prepare(_ content: ImageContent) throws -> ImageContent {
        let reduced = settings.scale == .single ? try content.reduced() : content
        guard settings.colorProfile == .srgb, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return reduced }
        return try reduced.converted(to: sRGB)
    }

    public func png(_ content: ImageContent) async throws -> Data {
        try await withLook(for: content, opaque: false) { look in
            try content.read {
                try PixelCore.png($0, look: look, colorProfile: profile(of: content), pixelsPerPoint: content.scale)
            }
        }
    }

    public func file(_ content: ImageContent) async throws -> Data {
        guard settings.format != .png else { return try await png(content) }
        let picture = try await withLook(for: content, opaque: !settings.format.hasTransparency) { look in
            let size = try PixelCore.size(contentWidth: content.region.width, contentHeight: content.region.height, look: look)
            guard let result = Bitmap(width: size.width, height: size.height, colorSpace: content.picture.colorSpace) else {
                throw ExportError.memory
            }
            try content.read { image in
                try result.write { try PixelCore.render(image, look: look, into: $0, width: size.width, height: size.height, stride: $1) }
            }
            return result
        }
        return try await encoder.encode(picture, job: job(pixelsPerPoint: content.scale, profile: profile(of: content)))
    }

    /// A small version of the finished image with its look, at most `side` pixels wide and high. Always a PNG.
    public func preview(of content: ImageContent, side: CGFloat = 640) async throws -> Data {
        let padding = settings.look.padding, size = content.size
        let width = size.width + padding.left + padding.right, height = size.height + padding.top + padding.bottom
        return try await png(prepare(content.shrunk(by: side / (max(width, height, 1) * content.scale))))
    }

    public func job(pixelsPerPoint: CGFloat, profile: Data?) -> EncodeJob {
        EncodeJob(format: settings.format, quality: settings.quality, pixelsPerPoint: pixelsPerPoint, colorProfile: profile)
    }

    private func profile(of content: ImageContent) -> Data? { content.picture.colorSpace.copyICCData() as Data? }

    private func withLook<Result>(for content: ImageContent, opaque: Bool, _ body: (Look) throws -> Result) async throws -> Result {
        let style = settings.look
        var look = Look(
            scale: content.scale, cornerRadius: content.isShaped ? OutputLook.systemCornerRadius : style.cornerRadius(forContent: content.size),
            contentIsShaped: content.isShaped, shadowSigma: style.shadow?.sigma ?? 0, shadowOffsetY: style.shadow?.offsetY ?? 0,
            shadowOpacity: style.shadow?.opacity ?? 0, paddingTop: style.padding.top, paddingLeft: style.padding.left,
            paddingBottom: style.padding.bottom, paddingRight: style.padding.right)
        if case .gradient(let stops, let angle) = style.backdrop {
            look.stops = stops.map { ColorStop(position: $0.position, red: $0.color.red, green: $0.color.green, blue: $0.color.blue) }
            look.gradientAngle = angle
        } else if style.backdrop == .wallpaper {
            let size = try PixelCore.size(contentWidth: content.region.width, contentHeight: content.region.height, look: look)
            if let wallpaper = await Wallpaper.picture(for: content.display, covering: size, colorSpace: content.picture.colorSpace) {
                return try wallpaper.read { image in
                    look.backdrop = image
                    return try body(look)
                }
            }
            look.stops = [ColorStop(position: 0, red: 0x3A, green: 0x3D, blue: 0x46)]
        } else if opaque {
            look.stops = [ColorStop(position: 0, red: 255, green: 255, blue: 255)]
        }
        return try body(look)
    }
}
