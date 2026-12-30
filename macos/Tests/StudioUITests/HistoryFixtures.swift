import AppKit
import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit
@testable import StudioUI

/// Captures, preferences and a Studio that vanish with the test.
final class TemporaryHistory {
    let preferences = TemporaryPreferences()
    let outbox = Outbox()
    let store: CaptureStore
    let studio: Studio
    /// The windows somebody has asked for.
    private(set) var shown: [StudioWindow] = []
    private(set) var closed: [StudioWindow] = []

    init(reader: any TextReading = ReaderProcess(), pasteboard: NSPasteboard = .general) {
        let name = "screenshot-history-" + UUID().uuidString
        store = CaptureStore(root: FileManager.default.temporaryDirectory.appending(path: name))
        studio = Studio(
            preferences: preferences.store, service: ScriptedUpdates(), captures: store, reader: reader, pasteboard: pasteboard,
            send: outbox.send)
        studio.show = { [weak self] in self?.shown.append($0) }
        studio.close = { [weak self] in self?.closed.append($0) }
    }

    isolated deinit { try? FileManager.default.removeItem(at: store.root) }

    /// A capture of a single color, by default 120 by 80 pixels at two pixels per point.
    @discardableResult
    func add(
        _ appName: String? = "Safari", kind: CaptureEntry.Kind = .window, daysAgo: Double = 0, width: Int = 120,
        height: Int = 80, color: UInt32 = 0xFFFF_0000, style: OutputStyle = .plain, text: String? = nil,
        marks: MarkDocument? = nil, isTemporary: Bool = false
    ) throws -> CaptureEntry {
        let entry = CaptureEntry(
            date: Date(timeIntervalSinceNow: -86_400 * daysAgo), kind: kind, appName: appName, width: width,
            height: height, scale: 2, style: style, hasMarks: marks != nil, text: text, isTemporary: isTemporary)
        let image = try solidPicture(width, height, color).read { try PixelCore.png($0, pixelsPerPoint: 2) }
        try store.add(entry, image: image, marks: marks?.toJson(), preview: image)
        return entry
    }
}

nonisolated func solidPicture(_ width: Int, _ height: Int, _ color: UInt32) -> Bitmap {
    let picture = Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)!
    picture.write { bytes, stride in
        for y in 0..<height {
            let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
            for x in 0..<width { row[x] = color }
        }
    }
    return picture
}

/// For a picture of 60 by 40 points: only its right half is left, and a green box covers all of that.
func croppedAndCovered() -> MarkDocument {
    let marks = MarkDocument.forPicture(width: 60, height: 40)
    var style = markStyle(tool: .rectangle)
    style.fill = .solid
    style.color = 0x00FF00
    marks.begin(tool: .rectangle, style: style, at: MarkPoint(x: 0, y: 0))
    marks.drag(to: MarkPoint(x: 60, y: 40), modifiers: MarkModifiers(proportional: false, fromCenter: false))
    _ = marks.finish()
    marks.crop(area: MarkArea(x: 30, y: 0, width: 30, height: 40))
    return marks
}
