import CoreGraphics
import CoreVideo
import Foundation
import IOSurface
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct CheckedJobTests {
    private let surface: IOSurface

    init() throws { surface = try pixels(width: 64, height: 40) { _, _ in 0 }.surface }

    private func check(
        _ region: CGRect = CGRect(x: 0, y: 0, width: 64, height: 40), scale: Double = 2, languages: [String] = []
    ) throws -> CheckedJob {
        try CheckedJob(ReadJob(region: region, scale: scale, languages: languages), of: surface)
    }

    @Test func takesWholePixels() throws {
        #expect(try check().region == PixelRect(x: 0, y: 0, width: 64, height: 40))
        let region = CGRect(x: 9.9999, y: 5.2, width: 20.0002, height: 34.8)
        #expect(try check(region).region == PixelRect(x: 10, y: 5, width: 20, height: 35))
        #expect(try check(languages: ["zh-Hant-TW", "en_US", "ja"]).languages.count == 3)
    }

    @Test(arguments: [
        CGRect(x: -1, y: 0, width: 10, height: 10), CGRect(x: 0, y: 0, width: 65, height: 40),
        CGRect(x: 0, y: 1, width: 64, height: 40), CGRect(x: 5, y: 5, width: 0, height: 10),
        CGRect(x: 1e300, y: 0, width: 10, height: 10), CGRect(x: 0, y: 0, width: CGFloat.nan, height: 10),
        CGRect(x: 0, y: 0, width: CGFloat.infinity, height: 10), .null, .infinite,
    ]) func refusesOtherRegions(region: CGRect) {
        #expect(throws: ReaderError.badInput) { try check(region) }
    }

    @Test(arguments: [0, -1, 0.4, 9, Double.nan, .infinity]) func refusesOtherScales(scale: Double) {
        #expect(throws: ReaderError.badInput) { try check(scale: scale) }
    }

    @Test func refusesOtherLanguages() {
        let lists: [[String]] = [[""], ["zh Hant"], ["en\u{0}"], [String(repeating: "a", count: 36)],
                                 Array(repeating: "en", count: 21)]
        for languages in lists {
            #expect(throws: ReaderError.badInput) { try check(languages: languages) }
        }
    }

    @Test func refusesOtherPixels() throws {
        let surface = try #require(IOSurface(properties: [
            .width: 64, .height: 40, .bytesPerElement: 4, .pixelFormat: kCVPixelFormatType_32RGBA,
        ]))
        let job = ReadJob(region: CGRect(x: 0, y: 0, width: 64, height: 40), scale: 2)
        #expect(throws: ReaderError.badInput) { try CheckedJob(job, of: surface) }
    }

    @Test func errorsOfTheSystemKeepTheirWordsToThemselves() {
        let error = NSError(domain: "Vision", code: 5, userInfo: [NSLocalizedDescriptionKey: "hunter2"])
        #expect(ReaderError.reason(for: error) == "Vision 5")
        #expect(ReaderError.reason(for: ReaderError.badInput) == "badInput")
        #expect(ReaderError.reason(for: CancellationError()) == "cancelled")
    }
}
