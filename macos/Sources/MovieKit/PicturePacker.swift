import CoreVideo
import VideoToolbox

/// Brings finished pictures into the form in which encoders work. They hold on to a dozen pictures at once, and in this form
/// each of them takes up less than half as much.
final class PicturePacker {
    private let session: VTPixelTransferSession
    private let pool: CVPixelBufferPool

    init(width: Int, height: Int) throws {
        var session: VTPixelTransferSession?, pool: CVPixelBufferPool?
        VTPixelTransferSessionCreate(allocator: nil, pixelTransferSessionOut: &session)
        let attributes: [CFString: Any] = [
            kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, kCVPixelBufferWidthKey: width,
            kCVPixelBufferHeightKey: height, kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary,
        ]
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &pool)
        guard let session, let pool else { throw MovieError.failed }
        VTSessionSetProperty(session, key: kVTPixelTransferPropertyKey_DestinationYCbCrMatrix, value: kCVImageBufferYCbCrMatrix_ITU_R_709_2)
        self.session = session
        self.pool = pool
    }

    deinit { VTPixelTransferSessionInvalidate(session) }

    func packed(_ picture: CVPixelBuffer) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made)
        guard let result = made, VTPixelTransferSessionTransferImage(session, from: picture, to: result) == noErr else { throw MovieError.failed }
        CVBufferPropagateAttachments(picture, result)
        CVBufferRemoveAttachment(result, kCVImageBufferAlphaChannelModeKey)
        CVBufferSetAttachment(result, kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_709_2, .shouldPropagate)
        return result
    }
}
