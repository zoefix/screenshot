import Foundation
import IOSurface

/// The service that writes every format other than PNG. Its process ends as soon as nobody needs it, and takes the
/// memory of the system's encoders with it.
@objc public protocol EncoderProtocol {
    /// `job` is an `EncodeJob` as JSON. The reply carries either the finished file or the reason there is none.
    func encode(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)

    /// The same for an image that is already a file.
    func convert(_ image: Data, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void)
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
