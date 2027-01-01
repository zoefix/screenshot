import CoreGraphics
import Export
import Foundation
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// `spec/fixtures/history` has a capture that the app for the Mac has written, and one of the app for Windows. Each has to open
/// in both.
@Suite struct SharedHistoryTests {
    private static let folder = URL(filePath: #filePath).deletingLastPathComponent()
        .appending(path: "../../../spec/fixtures/history", directoryHint: .isDirectory).standardizedFileURL
    private let store = CaptureStore(root: folder)

    private func capture(of kind: CaptureEntry.Kind) throws -> StoredCapture {
        let entry = try #require(store.entries().first { $0.kind == kind })
        #expect(entry.hasMarks && !entry.isTemporary && store.preview(of: entry.id) != nil)
        return try StoredCapture(entry, in: store)
    }

    @Test func opensACaptureOfTheMac() throws {
        let capture = try capture(of: .window)
        #expect(capture.entry.appName == "Notes" && capture.entry.style == .backdrop && capture.entry.text == "Hello")
        #expect(capture.original.region.width == 200 && capture.original.region.height == 100)
        // A green box lies on a red picture, in the colors of a display that has more of them than most.
        let finished = try capture.finished().picture
        let (red, green, blue) = try #require(finished.color(x: 60, y: 40))
        #expect(green > 240 && red < 130 && blue < 90)
    }

    @Test func opensACaptureOfWindows() throws {
        let capture = try capture(of: .selection)
        #expect(capture.entry.apps?.isEmpty == false && capture.entry.scale >= 1)
        let original = capture.original, finished = try capture.finished()
        #expect(original.region.width == capture.entry.width && original.region.height == capture.entry.height)
        #expect(finished.region.width == original.region.width)
    }
}
