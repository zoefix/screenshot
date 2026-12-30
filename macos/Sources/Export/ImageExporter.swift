import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Writes formats other than PNG. The app uses the encoder service, checks an encoder in their own process.
public protocol ImageEncoding: Sendable {
    /// `light` is for formats that can hold it, and `EncodeJob.lightPlace` says where it belongs.
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data
    func convert(_ image: Data, job: EncodeJob) async throws -> Data
}

extension ImageEncoding {
    public func encode(_ picture: Bitmap, job: EncodeJob) async throws -> Data { try await encode(picture, light: nil, job: job) }
}

/// Turns content into a finished file. Large buffers live only as long as the calls.
public struct ImageExporter: Sendable {
    public let settings: ExportSettings
    public let encoder: any ImageEncoding
    private let backdrops: BackdropPictures

    public init(settings: ExportSettings, encoder: any ImageEncoding, backdrops: BackdropPictures = BackdropPictures()) {
        self.settings = settings
        self.encoder = encoder
        self.backdrops = backdrops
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
        var job = job(pixelsPerPoint: content.scale, profile: profile(of: content))
        if let light = content.light, job.format.holdsLight {
            job.lightPlace = place(of: content)
            return try await encoder.encode(picture, light: light, job: job)
        }
        return try await encoder.encode(picture, job: job)
    }

    /// A small version of the finished image with its look, at most `side` pixels wide and high. Always a PNG.
    public func preview(of content: ImageContent, side: CGFloat = 640) async throws -> Data {
        let size = content.size, padding = settings.look.padding(around: size, scale: content.scale)
        let width = size.width + padding.left + padding.right, height = size.height + padding.top + padding.bottom
        return try await png(prepare(content.shrunk(by: side / (max(width, height, 1) * content.scale))))
    }

    public func job(pixelsPerPoint: CGFloat, profile: Data?) -> EncodeJob {
        EncodeJob(format: settings.format, quality: settings.quality, pixelsPerPoint: pixelsPerPoint, colorProfile: profile)
    }

    /// Where the content is in the finished image, in pixels.
    private func place(of content: ImageContent) -> CGRect {
        let padding = settings.look.padding(around: content.size, scale: content.scale)
        return CGRect(
            x: (padding.left * content.scale).rounded(), y: (padding.top * content.scale).rounded(), width: CGFloat(content.region.width),
            height: CGFloat(content.region.height))
    }

    private func profile(of content: ImageContent) -> Data? { content.picture.colorSpace.copyICCData() as Data? }

    private func withLook<Result>(for content: ImageContent, opaque: Bool, _ body: (Look) throws -> Result) async throws -> Result {
        let style = settings.look, size = (width: content.region.width, height: content.region.height)
        var look = Look(style, around: size, scale: content.scale, isShaped: content.isShaped)
        if opaque, style.backdrop == nil { look.stops = [ColorStop(position: 0, red: 255, green: 255, blue: 255)] }
        var picture: Bitmap?
        if let backdrop = style.backdrop, backdrop.isPicture {
            let canvas = try PixelCore.size(contentWidth: size.width, contentHeight: size.height, look: look)
            picture = await Wallpaper.picture(
                for: backdrop, on: content.display, covering: canvas, colorSpace: content.picture.colorSpace, from: backdrops)
        }
        guard let picture else { return try look.withWatermark(style.watermark, around: size, body) }
        return try picture.read { image in
            look.backdrop = image
            return try look.withWatermark(style.watermark, around: size, body)
        }
    }
}
