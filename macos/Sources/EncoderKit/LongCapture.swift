import Foundation
import IOSurface
import ScreenshotCore
import ScreenshotKit

/// A long capture: the pictures of one connection, put together in a file that nobody else can open.
final class LongCapture {
    private let scale: Double
    private let stitcher: Stitcher

    init(_ job: StitchJob) throws {
        let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        // The stitcher has removed it by then, unless something went wrong.
        defer { try? FileManager.default.removeItem(at: file) }
        let attributes: [FileAttributeKey: Any] = [.posixPermissions: 0o600]
        guard FileManager.default.createFile(atPath: file.path, contents: nil, attributes: attributes) else {
            throw EncoderError.failed
        }
        scale = job.scale
        stitcher = try Stitcher(
            file: file, width: job.width, height: job.height, isHorizontal: job.isHorizontal, scale: job.scale)
    }

    func add(_ surface: IOSurface) throws -> StitchProgress {
        let step = try surface.read { try stitcher.add($0) }
        let result: StitchProgress.Result = switch step.result {
        case .appended: .appended
        case .unchanged: .unchanged
        case .lost: .lost
        case .full: .full
        }
        return StitchProgress(result: result, length: step.length, position: step.position)
    }

    func preview(fitting size: CGSize) throws -> Bitmap {
        try stitcher.read { try PixelScaler.preview(of: $0, fitting: size) }
    }

    /// The finished file. Asking again with other wishes is fine, but after the first time there are no more pictures.
    func finish(_ export: StitchExport, backdrop: IOSurface?) throws -> Data {
        try stitcher.finish { image -> Data in
            guard let backdrop else { return try LongImageWriter.file(of: image, scale: scale, export: export) }
            return try backdrop.read {
                try LongImageWriter.file(of: image, scale: scale, export: export, backdrop: $0)
            }
        }
    }
}
