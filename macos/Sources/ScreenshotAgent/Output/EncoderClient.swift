import Export
import Foundation
import ScreenshotKit

/// Writes files in the encoder service. One connection per image, so the service can end right after.
nonisolated struct EncoderClient: ImageEncoding {
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job), connection = ServiceConnection.encoder()
        defer { connection.close() }
        return try await connection.call { $0.encode(picture.surface, light: light?.surface, job: description, reply: $1.reply) }
    }

    func convert(_ image: Data, job: EncodeJob) async throws -> Data {
        let description = try JSONEncoder().encode(job), connection = ServiceConnection.encoder()
        defer { connection.close() }
        return try await connection.call { $0.convert(image, job: description, reply: $1.reply) }
    }
}

nonisolated extension ServiceConnection where Service == any EncoderProtocol {
    static func encoder() -> ServiceConnection {
        ServiceConnection(AppIdentity.encoderBundleID, (any EncoderProtocol).self, ping: { $0.ping(reply: $1) })
    }
}
