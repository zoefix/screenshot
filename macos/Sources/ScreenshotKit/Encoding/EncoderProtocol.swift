import Foundation
import IOSurface

/// The service that writes every format other than PNG. Its process ends as soon as nobody needs it, and takes the
/// memory of the system's encoders with it.
@objc public protocol EncoderProtocol {
    /// Replies at once, whatever the service is doing.
    func ping(reply: @escaping @Sendable () -> Void)

    /// `job` is an `EncodeJob` as JSON, and `light` a `BrightPicture` if there is one. The reply carries either the finished file or the
    /// reason there is none.
    func encode(_ surface: IOSurface, light: IOSurface?, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)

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

    /// Makes another movie, an animation or a sound file of a movie. `job` is a `MovieExport` as JSON. The reply has the
    /// reason if there is no file.
    func export(_ job: Data, reply: @escaping @Sendable (String?) -> Void)
}

public struct MovieExport: Codable, Sendable, Equatable {
    /// Leads to the folder of both files. A plain bookmark gives a sandboxed process access to it.
    public var folder: Data
    /// Names of files in that folder.
    public var source: String
    public var target: String
    public var job: MovieJob

    public init(folder: Data, source: String, target: String, job: MovieJob) {
        self.folder = folder
        self.source = source
        self.target = target
        self.job = job
    }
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
    /// Where in the image the bright picture belongs, in pixels from the upper left corner.
    public var lightPlace: CGRect?

    public init(format: ImageFormat, quality: Double, pixelsPerPoint: Double, colorProfile: Data?, lightPlace: CGRect? = nil) {
        self.format = format
        self.quality = quality
        self.pixelsPerPoint = pixelsPerPoint
        self.colorProfile = colorProfile
        self.lightPlace = lightPlace
    }
}

extension ImageFormat: Codable {}
