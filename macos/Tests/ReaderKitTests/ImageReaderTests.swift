import CoreGraphics
import CoreImage
import CoreImage.CIFilterBuiltins
import Foundation
import ScreenshotKit
import Testing
@testable import ReaderKit

/// Real text and a real code, read by the system. The first time a new program does this, the system gets its models
/// ready for it, which takes a while.
@Suite(.serialized, .timeLimit(.minutes(3))) struct ImageReaderTests {
    @Test func readsText() async throws {
        let page = try picture(width: 1200, height: 520) { context in
            try context.write("About pictures", x: 60, y: 420, size: 64)
            try context.write("Every picture stays on this Mac until you", x: 60, y: 320, size: 36)
            try context.write("decide to share it with somebody.", x: 60, y: 272, size: 36)
            try context.write("螢幕截圖會留在這台電腦上", x: 60, y: 170, size: 36)
            try context.write("Write to anna@example.com", x: 60, y: 70, size: 36)
        }
        let result = try await ImageReader.read(page.surface, job: ReadJob(page, findsText: true, findsSecrets: true))
        #expect(result.blocks.map(\.text) == [
            "About pictures", "Every picture stays on this Mac until you decide to share it with somebody.",
            "螢幕截圖會留在這台電腦上", "Write to anna@example.com",
        ])
        #expect(result.blocks.map(\.lines.count) == [1, 2, 1, 1])
        let title = try #require(result.blocks.first?.area)
        #expect(title.contains(CGPoint(x: 100, y: 80)) && title.maxX > 400 && title.maxY < 130)

        #expect(result.secrets.map(\.kind) == [.email])
        let area = try #require(result.secrets.first?.areas.first)
        #expect(area.contains(CGPoint(x: 400, y: 438)))
        // The words in front of the address stay readable, and so does the line above it.
        #expect(area.minX > 150 && area.minY > 380 && area.maxX < 640 && area.maxY < 490)
    }

    @Test func readsACodeThatNoTileHasSeenAsAWhole() async throws {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data("https://example.com/?q=1".utf8)
        let pattern = try #require(filter.outputImage), renderer = CIContext(options: [.useSoftwareRenderer: true])
        let code = try #require(renderer.createCGImage(pattern, from: pattern.extent))
        // One tile ends at 2608 from the left, and the next one begins at 2512.
        let place = CGRect(x: 2250, y: 400, width: 620, height: 620)
        let page = try picture(width: 5120, height: 1400) { context in
            context.interpolationQuality = .none
            let bottom = 1400 - place.maxY
            context.draw(code, in: CGRect(x: place.minX, y: bottom, width: place.width, height: place.height))
        }
        let result = try await ImageReader.read(page.surface, job: ReadJob(page, findsCodes: true))
        #expect(result.codes.map(\.text) == ["https://example.com/?q=1"])
        let found = try #require(result.codes.first)
        #expect(found.isQR && found.area.width > 400)
        #expect(place.insetBy(dx: -10, dy: -10).contains(found.area))
        #expect(result.blocks.isEmpty && result.secrets.isEmpty)
    }

    /// What the system gets ready with.
    @Test func theSampleHasTextInBothScripts() async throws {
        let sample = try #require(Sample.picture(for: ["en-US", "zh-TW", "ja-JP"]))
        let result = try await ImageReader.read(sample.surface, job: ReadJob(sample, findsText: true))
        #expect(result.blocks.map(\.text) == ["Screenshot", "螢幕截圖"])
    }

    @Test func aCancelledRequestEnds() async throws {
        let page = try picture(width: 400, height: 200) { _ in }
        let reading = Task { () async throws -> ReadResult in
            while !Task.isCancelled { await Task.yield() }
            return try await ImageReader.read(page.surface, job: ReadJob(page, findsText: true))
        }
        reading.cancel()
        await #expect(throws: CancellationError.self) { try await reading.value }
    }
}
