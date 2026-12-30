import Foundation
import ScreenshotCore
import ScreenshotKit

/// Turns a long image into a file, with its finished look and in any format.
enum LongImageWriter {
    /// `scale` is the number of pixels per point of the image.
    static func file(
        of image: PixelImage, scale: Double, export: StitchExport, backdrop: PixelImage? = nil
    ) throws -> Data {
        guard export.isReduced, scale > 1 else { return try finished(image, scale, export, backdrop) }
        let reduced = try PixelScaler.reduced(image, by: scale)
        return try withExtendedLifetime(reduced) { try finished(reduced.image, 1, export, backdrop) }
    }

    private static func finished(
        _ image: PixelImage, _ scale: Double, _ export: StitchExport, _ backdrop: PixelImage?
    ) throws -> Data {
        let job = export.file
        guard export.look.isVisible else { return try write(image, job) }
        var look = Look(export.look, scale: scale)
        look.backdrop = backdrop
        if !job.format.hasTransparency, look.stops.isEmpty, backdrop == nil {
            look.stops = [ColorStop(position: 0, red: 255, green: 255, blue: 255)]
        }
        // This one never exists as a whole.
        guard job.format != .png else { return try png(image, look, job) }
        let (width, height) = try PixelCore.size(contentWidth: image.width, contentHeight: image.height, look: look)
        guard max(width, height) <= ImageFileWriter.longestSide(for: job.format) else { throw EncoderError.tooLarge }
        let canvas = try PixelFile(width: width, height: height)
        return try withExtendedLifetime(canvas) { () -> Data in
            try PixelCore.render(
                image, look: look, into: canvas.bytes, width: width, height: height, stride: canvas.stride)
            return try write(canvas.image, job)
        }
    }

    private static func write(_ image: PixelImage, _ job: EncodeJob) throws -> Data {
        try job.format == .png ? png(image, nil, job) : ImageFileWriter.write(image, job: job)
    }

    private static func png(_ image: PixelImage, _ look: Look?, _ job: EncodeJob) throws -> Data {
        // Nothing but a real profile gets into the file.
        _ = try ImageFileWriter.colorSpace(of: job)
        return try PixelCore.png(
            image, look: look, colorProfile: job.colorProfile, pixelsPerPoint: job.pixelsPerPoint)
    }
}

private extension ExportLook {
    /// Whether it makes any difference. A shadow and a backdrop need room around the image or round corners.
    var isVisible: Bool {
        [cornerRadius, paddingTop, paddingLeft, paddingBottom, paddingRight].contains { $0 != 0 }
    }
}

private extension Look {
    init(_ look: ExportLook, scale: Double) {
        self.init(
            scale: scale, cornerRadius: look.cornerRadius, shadowSigma: look.shadowSigma,
            shadowOffsetY: look.shadowOffsetY, shadowOpacity: look.shadowOpacity, paddingTop: look.paddingTop,
            paddingLeft: look.paddingLeft, paddingBottom: look.paddingBottom, paddingRight: look.paddingRight,
            stops: look.stops.map {
                ColorStop(position: $0.position, red: $0.color.red, green: $0.color.green, blue: $0.color.blue)
            },
            gradientAngle: look.gradientAngle)
    }
}
