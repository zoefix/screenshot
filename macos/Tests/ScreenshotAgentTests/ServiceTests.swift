import CoreGraphics
import Export
import Foundation
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// The services exist only inside of the app. Whoever asks one that is not there gets an error instead of waiting forever.
@MainActor @Suite struct ServiceTests {
    private func picture() throws -> Bitmap {
        try #require(Bitmap(width: 8, height: 8, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!))
    }

    @Test(.timeLimit(.minutes(1))) func encodingWithoutTheServiceFails() async throws {
        let picture = try picture(), job = EncodeJob(format: .jpeg, quality: 0.8, pixelsPerPoint: 1, colorProfile: nil)
        await #expect(throws: ExportError.self) { try await EncoderClient().encode(picture, job: job) }
        await #expect(throws: ExportError.self) { try await EncoderClient().convert(Data([1]), job: job) }
        await #expect(throws: ExportError.self) { _ = try await ImageDecoder.decode(Data([1])) }
    }

    @Test(.timeLimit(.minutes(1))) func aLongCaptureWithoutTheServiceFails() async throws {
        await #expect(throws: ExportError.self) {
            _ = try await StitchClient(job: StitchJob(width: 8, height: 8, isHorizontal: false, scale: 1))
        }
    }

    @Test(.timeLimit(.minutes(1))) func readingWithoutTheServiceFails() async throws {
        let picture = try picture(), job = ReadJob(region: CGRect(x: 0, y: 0, width: 8, height: 8), scale: 1)
        await #expect(throws: (any Error).self) { try await ReaderClient().read(picture, job: job) }
    }
}
