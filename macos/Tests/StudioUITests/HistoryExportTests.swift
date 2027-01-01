import CoreGraphics
import Export
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct HistoryExportTests {
    private let history = TemporaryHistory()
    private var exporter: HistoryExporter { HistoryExporter(store: history.store) }

    private func settings(_ style: OutputStyle = .plain) -> ExportSettings {
        ExportSettings(history.preferences.store, style: style)
    }

    /// Saves next to the captures instead of into the folder of the user.
    private func saver() -> FileSaver {
        var saver = FileSaver(history.preferences.store)
        saver.folder = history.store.root.appending(path: "Saved", directoryHint: .isDirectory)
        saver.template = "{app} {width}x{height}"
        return saver
    }

    /// The colors of a PNG, whatever is written in it.
    private func picture(_ png: Data) throws -> Bitmap {
        let file = history.store.root.appending(path: UUID().uuidString + ".png")
        try png.write(to: file)
        return try StoredImage.load(file, scale: 1).picture
    }

    @Test func whatIsCoveredIsNotInTheImage() async throws {
        let entry = try history.add(marks: croppedAndCovered())
        let result = try picture(await exporter.png(entry, settings()))
        #expect(result.width == 60 && result.height == 80)
        #expect(result.color(x: 2, y: 40)! == (0, 255, 0) && result.color(x: 40, y: 40)! == (0, 255, 0))
        // The capture itself has not changed.
        let original = try StoredCapture(entry, in: history.store).original
        #expect(original.region.width == 120 && original.picture.color(x: 100, y: 40)! == (255, 0, 0))
    }

    @Test func savesUnderTheNameOfTheUser() async throws {
        let entry = try history.add("Notes", marks: croppedAndCovered())
        let first = try await exporter.save(entry, settings(), saver())
        let second = try await exporter.save(entry, settings(), saver())
        #expect(first.lastPathComponent == "Notes 60x80.png" && second.lastPathComponent == "Notes 60x80 2.png")
        let shared = try await exporter.share(entry, settings(), saver())
        defer { try? FileManager.default.removeItem(at: shared.deletingLastPathComponent()) }
        #expect(shared.lastPathComponent == "Notes 60x80.png" && shared.deletingLastPathComponent() != saver().folder)
        let folder = try FileManager.default.attributesOfItem(atPath: shared.deletingLastPathComponent().path)
        #expect((folder[.posixPermissions] as? NSNumber)?.intValue == 0o700)
    }

    @Test func combinesFromTheOldestToTheNewest() async throws {
        let new = try history.add("Safari", daysAgo: 1, color: 0xFF00_00FF)
        let old = try history.add("Safari", daysAgo: 2, width: 60, marks: nil)
        let below = try await exporter.combine(
            [new, old], isVertical: true, style: .plain, isTemporary: false, settings())
        #expect(below.width == 120 && below.height == 160 && below.scale == 2 && below.kind == .selection)
        #expect(below.appName == "Safari" && history.store.preview(of: below.id) != nil)
        let kept = try #require(history.store.entry(below.id))
        let result = try StoredCapture(kept, in: history.store).original.picture
        #expect(result.color(x: 60, y: 20)! == (255, 0, 0) && result.color(x: 60, y: 120)! == (0, 0, 255))
        // The smaller one is in the middle, with nothing beside it.
        #expect(result.color(x: 10, y: 20)! == (0, 0, 0))
        let other = try history.add(nil, kind: .selection, marks: croppedAndCovered())
        let beside = try await exporter.combine(
            [other, new], isVertical: false, style: .plain, isTemporary: true, settings())
        #expect(beside.width == 180 && beside.height == 80 && beside.appName == nil && beside.isTemporary)
    }

    @Test func refusesWhatNoMemoryCouldHold() async throws {
        let entries = (0..<2).map { _ in
            CaptureEntry(kind: .long, appName: nil, width: 12_000, height: 12_000, scale: 1, style: .plain)
        }
        // None of them can even be read, so this is about their sizes alone.
        for entry in entries { try history.store.add(entry, image: Data(), marks: nil, preview: nil) }
        await #expect(throws: HistoryFailure.tooLarge) {
            try await exporter.combine(entries, isVertical: true, style: .plain, isTemporary: false, settings())
        }
    }

    @Test func knowsHowManyPixelsAreEnough() {
        func factor(_ width: CGFloat, _ height: CGFloat, room side: CGFloat, isLong: Bool = false) -> CGFloat {
            let pixels = CGSize(width: width, height: height), room = CGSize(width: side, height: side)
            return HistoryPicture.factor(for: pixels, in: room, isLong: isLong)
        }
        #expect(factor(4000, 2000, room: 1000) == 0.25)
        #expect(factor(400, 200, room: 1000) == 1, "it never grows")
        // Of a long one the short side counts.
        #expect(factor(2000, 8000, room: 1000, isLong: true) == 0.5)
        #expect(factor(8000, 2000, room: 1000, isLong: true) == 0.5)
        // No graphics card would take more, and no window needs that many.
        #expect(factor(1000, 64_000, room: 1000, isLong: true) == 0.25)
        #expect(factor(8000, 8000, room: 8000) == 0.5)
    }

    @Test func thePreviewIsNotStretched() async throws {
        let entry = try history.add(marks: croppedAndCovered())
        // It was made before the image was cropped.
        let picture = try #require(await HistoryPicture.preview(of: entry, in: history.store, settings()))
        #expect(picture.pixels == CGSize(width: 60, height: 80))
        #expect(abs(picture.size.width / picture.size.height - 1.5) < 0.01)
        let long = try history.add(kind: .long)
        #expect(await HistoryPicture.preview(of: long, in: history.store, settings()) == nil)
    }

    /// The window lays the text of an image over it, so it has to know where that is.
    @Test func knowsWhereTheImageIsInAnyShape() async throws {
        history.preferences.store[Key.outputRatio] = .square
        history.preferences.store[Key.backdropPadding] = 40
        history.preferences.store[Key.backdrop] = .graphite
        let entry = try history.add(color: 0xFFFF_0000, style: .backdrop), settings = settings(.backdrop)
        // 60 by 40 points, and as much below and above as it takes.
        let plan = try HistoryPicture.Plan(entry, in: history.store, settings.look)
        #expect(plan.size == CGSize(width: 140, height: 140) && plan.place == CGRect(x: 40, y: 50, width: 60, height: 40))
        let shown = try await HistoryPicture.load(entry, in: history.store, settings, room: CGSize(width: 2000, height: 2000))
        #expect(shown.image.width == 280 && shown.image.height == 280 && shown.place == plan.place)
        let result = try picture(await exporter.png(entry, settings))
        #expect(result.color(x: 140, y: 101)! == (255, 0, 0) && result.color(x: 140, y: 178)! == (255, 0, 0))
        #expect(result.color(x: 140, y: 97)!.red < 100 && result.color(x: 140, y: 182)!.red < 100)
    }

    @Test func draggedFilesAreReadyInTime() async throws {
        let entries = try (0..<4).map { try history.add("App \($0)", daysAgo: Double($0), marks: croppedAndCovered()) }
        let drag = HistoryDrag(store: history.store, preferences: history.preferences.store)
        #expect(!drag.isUnderway)
        let files = entries.compactMap { drag.file(for: $0, among: entries) }
        #expect(files.count == 4 && Set(files).count == 4 && drag.isUnderway)
        #expect(files.allSatisfy { FileManager.default.fileExists(atPath: $0.path) })
        drag.cancel()
        #expect(!drag.isUnderway && files.allSatisfy { !FileManager.default.fileExists(atPath: $0.path) })
    }

    @Test func takesOverNothingButImages() throws {
        let folder = history.store.root.appending(path: "Imports", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let image = folder.appending(path: "picture.png"), text = folder.appending(path: "notes.txt")
        try Data([1, 2, 3]).write(to: image)
        try Data([1, 2, 3]).write(to: text)
        let id = try #require(HistoryImport.copy(image, into: folder))
        #expect(UUID(uuidString: id) != nil)
        #expect(try Data(contentsOf: folder.appending(path: id)) == Data([1, 2, 3]))
        #expect(HistoryImport.copy(text, into: folder) == nil && HistoryImport.copy(folder, into: folder) == nil)
        #expect(HistoryImport.keep(Data(), in: folder) == nil)
        let missing = folder.appending(path: "missing.png")
        #expect(HistoryImport.copy(missing, into: folder) == nil)
    }

    @Test(arguments: [640, 700, 980, 1440, 2560, 5120] as [CGFloat])
    func rowsAreFull(width: CGFloat) {
        let layout = HistoryLayout(width: width), room = width - 2 * HistoryLayout.margin
        let used = layout.itemWidth * CGFloat(layout.columns) + HistoryLayout.gap * CGFloat(layout.columns - 1)
        #expect(used <= room && used > room - CGFloat(layout.columns))
        #expect(layout.itemWidth >= 176 && layout.itemWidth - 20 <= HistoryCell.longestSide)
    }
}
