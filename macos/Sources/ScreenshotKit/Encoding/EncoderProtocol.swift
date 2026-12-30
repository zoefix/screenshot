import Foundation
import IOSurface

/// The service that writes every format other than PNG. Its process ends as soon as nobody needs it, and takes the
/// memory of the system's encoders with it.
@objc public protocol EncoderProtocol {
    /// `job` is an `EncodeJob` as JSON. The reply carries either the finished file or the reason there is none.
    func encode(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// The same for an image that is already a file.
    func convert(_ image: Data, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// Decodes an image from elsewhere, so that nothing in it can harm the app. The reply has the pixels, BGRA and
    /// premultiplied, and an `ImageDescription` as JSON, or the reason there are none.
    func decode(_ image: Data, reply: @escaping @Sendable (IOSurface?, Data?, String?) -> Void)

    // A long capture. Each connection has one at a time, and it ends with the connection.

    /// `job` is a `StitchJob` as JSON. The reply has the reason if it cannot begin.
    func beginStitching(_ job: Data, reply: @escaping @Sendable (String?) -> Void)

    /// Adds the next picture. The reply has a `StitchProgress` as JSON or the reason there is none.
    func addToStitching(_ surface: IOSurface, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// A small picture of everything so far, no larger than `size`, whose long side runs along the capture.
    func previewStitching(size: CGSize, reply: @escaping @Sendable (IOSurface?) -> Void)

    /// `job` is a `StitchExport` as JSON; `backdrop` is the picture behind the image, if its look has one. The reply has
    /// the finished file, or the reason there is none.
    func finishStitching(_ job: Data, backdrop: IOSurface?, reply: @escaping @Sendable (Data?, String?) -> Void)
}

/// What `decode` found out about an image.
public struct ImageDescription: Codable, Sendable, Equatable {
    /// 1 unless the image says that it is sharper.
    public var pixelsPerPoint: Double
    public var colorProfile: Data

    public init(pixelsPerPoint: Double, colorProfile: Data) {
        self.pixelsPerPoint = pixelsPerPoint
        self.colorProfile = colorProfile
    }
}

public struct EncodeJob: Codable, Sendable, Equatable {
    public var format: ImageFormat
    /// 0 to 1.
    public var quality: Double
    public var pixelsPerPoint: Double
    public var colorProfile: Data?

    public init(format: ImageFormat, quality: Double, pixelsPerPoint: Double, colorProfile: Data?) {
        self.format = format
        self.quality = quality
        self.pixelsPerPoint = pixelsPerPoint
        self.colorProfile = colorProfile
    }
}

extension ImageFormat: Codable {}
