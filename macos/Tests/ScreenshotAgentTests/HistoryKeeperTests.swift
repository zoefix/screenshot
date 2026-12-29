import CoreGraphics
import Export
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

private nonisolated struct FakeReader: TextReading {
    var text = "Hello"

    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult {
        guard bitmap.width == Int(job.region.width), job.findsText, !job.findsCodes else { return ReadResult() }
        let blocks = text.split(separator: " ").map { TextBlock(lines: [], text: String($0), area: .zero) }
        return ReadResult(blocks: blocks)
    }
}

@Suite struct HistoryKeeperTests {
    private let settings = TemporaryPreferences()
    private let folder = TemporaryFolder()
    private var preferences: Preferences { settings.preferences }
    private var store: CaptureStore { CaptureStore(root: folder.url) }

    private func keeper(reading text: String = "Hello", hasPower: Bool = true) -> HistoryKeeper {
        let reader = HistoryReader(
            store: store, reader: FakeReader(text: text), decode: { _ in solidPicture(200, 100, 0xFF00_0000) },
            hasPower: { hasPower })
        return HistoryKeeper(preferences: preferences, store: store, reader: reader)
    }

    /// 100 by 50 points of a display that is 400 points wide, at two pixels per point, taken at 60, 40.
    private func content(space: CFString = CGColorSpace.sRGB) -> ImageContent {
        ImageContent(
            picture: solidPicture(800, 600, 0xFFFF_0000, space: space),
            region: PixelRect(x: 120, y: 80, width: 200, height: 100), scale: 2, origin: CGPoint(x: 60, y: 40),
            display: 1)
    }

    /// A green box from 80, 50 to 100, 70 on the desktop.
    private func marks() -> MarkDocument {
        let marks = MarkDocument()
        var style = markStyle(tool: .rectangle)
        style.fill = .solid
        style.color = 0x00FF00
        marks.begin(tool: .rectangle, style: style, at: MarkPoint(x: 80, y: 50))
        marks.drag(to: MarkPoint(x: 100, y: 70), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        _ = marks.finish()
        return marks
    }

    private func keep(
        _ keeper: HistoryKeeper, marks: MarkDocument? = nil, kind: CaptureEntry.Kind = .selection,
        bundleID: String? = "com.example.notes"
    ) -> String {
        keeper.keep(content(), marks: marks, style: .plain, kind: kind, appName: "Notes", bundleID: bundleID)
    }

    private func size(of file: URL) throws -> CGSize {
        let source = try #require(CGImageSourceCreateWithURL(file as CFURL, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        return CGSize(width: image.width, height: image.height)
    }

    private func eventually(_ condition: () -> Bool) async -> Bool {
        for _ in 0..<500 where !condition() { try? await Task.sleep(for: .milliseconds(10)) }
        return condition()
    }

    @Test func thePixelsAndTheMarksStayApart() async throws {
        let keeper = keeper(), id = keep(keeper, marks: marks(), kind: .window)
        let entry = try #require(await keeper.stored(id))
        #expect(entry.kind == .window && entry.appName == "Notes" && entry.style == .plain && !entry.isTemporary)
        #expect(entry.width == 200 && entry.height == 100 && entry.scale == 2 && entry.hasMarks)
        let capture = try StoredCapture(entry, in: store)
        #expect(capture.original.region.width == 200 && capture.original.region.height == 100)
        #expect(capture.original.picture.color(x: 60, y: 40)! == (255, 0, 0))
        // 90, 60 on the desktop is 30, 20 in the image.
        let finished = try capture.finished().picture
        #expect(finished.color(x: 60, y: 40)! == (0, 255, 0) && finished.color(x: 5, y: 5)! == (255, 0, 0))
        let file = try #require(store.preview(of: id)), preview = try StoredImage.load(file, scale: 1)
        #expect(preview.region.width == 200 && preview.picture.color(x: 60, y: 40)! == (0, 255, 0))
    }

    @Test func colorsStayThoseOfTheDisplay() async throws {
        let keeper = keeper()
        let id = keeper.keep(
            content(space: CGColorSpace.displayP3), marks: MarkDocument(), style: .transparent, kind: .display,
            appName: nil, bundleID: nil)
        let entry = try #require(await keeper.stored(id))
        #expect(!entry.hasMarks && store.marks(of: id) == nil)
        let source = try #require(CGImageSourceCreateWithURL(store.image(of: id) as CFURL, nil))
        let details = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
        #expect(details[kCGImagePropertyProfileName] as? String == "Display P3")
        let resolution = try #require(details[kCGImagePropertyDPIWidth] as? Double)
        #expect(abs(resolution - 144) < 1)
    }

    @Test func whatNobodyWantsToKeepIsTemporary() async throws {
        preferences[Key.historyExcludedApps] = "com.example.notes\ncom.example.bank"
        let keeper = keeper()
        let excluded = keep(keeper), other = keep(keeper, bundleID: "com.example.maps")
        let imported = keep(keeper, kind: .imported)
        #expect(await keeper.stored(excluded)?.isTemporary == true)
        #expect(await keeper.stored(other)?.isTemporary == false)
        #expect(await keeper.stored(imported)?.isTemporary == false)
        #expect(Set(keeper.recent(8).map(\.id)) == [other, imported])
        preferences[Key.keepsHistory] = false
        let unwanted = keep(keeper, kind: .imported)
        #expect(await keeper.stored(unwanted)?.isTemporary == true)
    }

    @Test func onlyTemporaryCapturesAreForgotten() async throws {
        let keeper = keeper(), kept = keep(keeper)
        preferences[Key.keepsHistory] = false
        let passing = keep(keeper)
        // Before it is even written.
        keeper.forget(passing)
        keeper.forget(kept)
        _ = await keeper.stored(kept)
        #expect(await eventually { store.entries().map(\.id) == [kept] })
        #expect(await keeper.stored(passing) == nil)
    }

    @Test func manyAtOnceAllArrive() async throws {
        let keeper = keeper(), ids = (0..<8).map { _ in keep(keeper) }
        for id in ids { #expect(await keeper.stored(id) != nil) }
        #expect(Set(keeper.recent(10).map(\.id)) == Set(ids))
        #expect(keeper.recent(3).count == 3)
    }

    @Test func aLongCaptureStaysAFile() async throws {
        let long = solidPicture(300, 6000, 0xFF00_00FF), keeper = keeper()
        let png = try long.read { try PixelCore.png($0) }
        let id = keeper.keep(
            longCapture: png, preview: solidPicture(60, 1200, 0xFF00_00FF), scale: 2, style: .plain, appName: "Safari",
            bundleID: nil)
        let entry = try #require(await keeper.stored(id))
        #expect(entry.kind == .long && entry.width == 300 && entry.height == 6000 && entry.scale == 2)
        #expect(try Data(contentsOf: store.image(of: id)) == png)
        // Where it begins, not a line of 32 by 640 pixels.
        let preview = try #require(store.preview(of: id))
        #expect(try size(of: preview) == CGSize(width: 60, height: 90))
        let broken = keeper.keep(
            longCapture: Data("PNG".utf8), preview: nil, scale: 2, style: .plain, appName: nil, bundleID: nil)
        #expect(await keeper.stored(broken) == nil)
    }

    @Test func textArrivesLaterIfItIsWanted() async throws {
        let without = keeper(), first = keep(without)
        _ = await without.stored(first)
        preferences[Key.historyReadsText] = true
        let with = keeper(reading: "Hello world"), second = keep(with), third = keep(with)
        #expect(await eventually { [second, third].allSatisfy { store.entry($0)?.text == "Hello\nworld" } })
        #expect(store.entry(first)?.text == nil)
    }

    @Test func nothingIsReadWithoutPowerOrPermission() async throws {
        preferences[Key.historyReadsText] = true
        let tired = keeper(hasPower: false), first = keep(tired)
        _ = await tired.stored(first)
        preferences[Key.historyExcludedApps] = "com.example.notes"
        let rested = keeper(), second = keep(rested), third = keep(rested, bundleID: nil)
        // They are read in this order, so nothing is left to come after the last one.
        #expect(await eventually { store.entry(third)?.text != nil })
        #expect(store.entry(first)?.text == nil && store.entry(second)?.text == nil)
    }

    @Test func cleaningFollowsThePreferences() async throws {
        let old = CaptureEntry(
            date: Date(timeIntervalSinceNow: -86_400 * 10), kind: .selection, appName: nil, width: 1, height: 1,
            scale: 1, style: .plain)
        try store.add(old, image: Data(), marks: nil, preview: nil)
        let keeper = keeper(), new = keep(keeper)
        _ = await keeper.stored(new)
        preferences[Key.historyDays] = 7
        keeper.clean()
        #expect(await eventually { store.entries().map(\.id) == [new] })
    }

    @Test func findsTheSizeOfAPNG() throws {
        let png = try solidPicture(513, 7, 0xFF00_0000).read { try PixelCore.png($0) }
        let size = try #require(HistoryWriter.size(ofPNG: png))
        #expect(size.width == 513 && size.height == 7)
        #expect(HistoryWriter.size(ofPNG: Data()) == nil && HistoryWriter.size(ofPNG: png.dropFirst()) == nil)
        #expect(HistoryWriter.size(ofPNG: png.prefix(23)) == nil)
    }
}
