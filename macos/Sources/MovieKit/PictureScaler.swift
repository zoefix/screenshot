import CoreVideo
import VideoToolbox

/// Cuts pictures out and brings them to another size or pixel format, on the graphics processor.
public final class PictureScaler {
    private let session: VTPixelTransferSession
    private let pool: CVPixelBufferPool
    private let aperture: ((_ width: Int, _ height: Int) -> CFDictionary)?

    public init(width: Int, height: Int, pixelFormat: OSType, crop: CGRect? = nil) throws {
        var session: VTPixelTransferSession?, pool: CVPixelBufferPool?
        VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &session)
        let attributes: [CFString: Any] = [
            kCVPixelBufferPixelFormatTypeKey: pixelFormat, kCVPixelBufferWidthKey: width, kCVPixelBufferHeightKey: height,
            kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary,
        ]
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &pool)
        guard let session, let pool else { throw MovieError.failed }
        self.session = session
        self.pool = pool
        // Counted from the center of the picture.
        aperture = crop.map { crop in
            { width, height in
                [
                    kCVImageBufferCleanApertureWidthKey: crop.width, kCVImageBufferCleanApertureHeightKey: crop.height,
                    kCVImageBufferCleanApertureHorizontalOffsetKey: crop.midX - CGFloat(width) / 2,
                    kCVImageBufferCleanApertureVerticalOffsetKey: crop.midY - CGFloat(height) / 2,
                ] as CFDictionary
            }
        }
        if crop != nil { VTSessionSetProperty(session, key: kVTPixelTransferPropertyKey_ScalingMode, value: kVTScalingMode_CropSourceToCleanAperture) }
        VTSessionSetProperty(session, key: kVTPixelTransferPropertyKey_DownsamplingMode, value: kVTDownsamplingMode_Average)
    }

    deinit { VTPixelTransferSessionInvalidate(session) }

    public func scaled(_ picture: CVPixelBuffer) throws -> CVPixelBuffer {
        var result: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &result)
        guard let result else { throw MovieError.failed }
        if let aperture {
            let area = aperture(CVPixelBufferGetWidth(picture), CVPixelBufferGetHeight(picture))
            CVBufferSetAttachment(picture, kCVImageBufferCleanApertureKey, area, .shouldNotPropagate)
        }
        guard VTPixelTransferSessionTransferImage(session, from: picture, to: result) == noErr else { throw MovieError.failed }
        CVBufferPropagateAttachments(picture, result)
        return result
    }
}
