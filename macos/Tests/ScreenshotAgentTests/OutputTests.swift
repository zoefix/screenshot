import CoreGraphics
import Export
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@Suite struct OutputTests {
    private let store = TemporaryPreferences()
    private var preferences: Preferences { store.preferences }
    private let loader = ContentLoader(source: FakeSource(), options: CaptureOptions())

    private func selection(_ rect: CGRect, window: WindowInfo? = nil, frames: [Frame] = []) -> Selection {
        Selection(
            rect: rect, window: window, frames: frames, displays: [FakeSource.left, FakeSource.right].filter { $0.frame.intersects(rect) },
            style: .plain, action: .copy, appName: nil)
    }

    private func decoded(_ data: Data) throws -> CGImage {
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        return try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
    }

    private func pixel(_ image: CGImage, _ x: Int, _ y: Int) -> [UInt8] {
        var pixel = [UInt8](repeating: 0, count: 4)
        let context = CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: -x, y: y - image.height + 1, width: image.width, height: image.height))
        return pixel
    }

    @Test func plainImagesAreExactlyThePixels() async throws {
        let content = try await loader.original(of: selection(CGRect(x: 10, y: 10, width: 100, height: 50)))
        #expect(content.region.width == 200 && content.region.height == 100)
        let exporter = ImageExporter(settings: ExportSettings(preferences, style: .plain), encoder: FailingEncoder())
        let image = try decoded(try await exporter.png(exporter.prepare(content)))
        #expect(image.width == 200 && image.height == 100)
        #expect(pixel(image, 0, 0) == [255, 0, 0, 255])
    }

    @Test func theTransparentStyleAddsRoomForTheShadow() async throws {
        let content = try await loader.original(of: selection(CGRect(x: 0, y: 0, width: 300, height: 200)))
        let exporter = ImageExporter(settings: ExportSettings(preferences, style: .transparent), encoder: FailingEncoder())
        let image = try decoded(try await exporter.png(content))
        #expect(image.width == 600 + 2 * 112 && image.height == 400 + 76 + 148)
        #expect(pixel(image, 0, 0)[3] == 0)
        // The corner is cut away, the middle of the edge is not.
        #expect(pixel(image, 112, 76)[0] == 0)
        #expect(pixel(image, 112 + 300, 76 + 200) == [255, 0, 0, 255])
        // Below the image lies the darkest part of the shadow.
        #expect((130...170).contains(pixel(image, 412, 76 + 400 + 4)[3]))
    }

    @Test func anAreaOverTwoDisplaysIsJoinedAtTheSharperScale() async throws {
        let content = try await loader.original(of: selection(CGRect(x: 350, y: 100, width: 100, height: 50)))
        #expect(content.scale == 2 && content.region.width == 200 && content.region.height == 100)
        let exporter = ImageExporter(settings: ExportSettings(preferences, style: .plain), encoder: FailingEncoder())
        let image = try decoded(try await exporter.png(content))
        #expect(pixel(image, 10, 50) == [255, 0, 0, 255])
        #expect(pixel(image, 190, 50) == [0, 0, 255, 255])
    }

    @Test func oneXHalvesARetinaImage() async throws {
        preferences[Key.imageScale] = .single
        let content = try await loader.original(of: selection(CGRect(x: 0, y: 0, width: 120, height: 80)))
        let exporter = ImageExporter(settings: ExportSettings(preferences, style: .plain), encoder: FailingEncoder())
        let image = try decoded(try await exporter.png(exporter.prepare(content)))
        #expect(image.width == 120 && image.height == 80)
        #expect(pixel(image, 60, 40) == [255, 0, 0, 255])
    }

    @Test func colorsAreConvertedToSRGB() async throws {
        let frame = Frame(display: FakeSource.left, picture: solidPicture(800, 600, 0xFF00_FF00, space: CGColorSpace.displayP3))
        let content = try await loader.original(of: selection(CGRect(x: 0, y: 0, width: 50, height: 50), frames: [frame]))
        let exporter = ImageExporter(settings: ExportSettings(preferences, style: .plain), encoder: FailingEncoder())
        let prepared = try exporter.prepare(content)
        #expect(prepared.picture.colorSpace.name == CGColorSpace.sRGB)
        #expect(prepared.region.width == 100)
    }

    @Test func aWindowKeepsItsOwnCorners() async throws {
        let shot = WindowShot(picture: solidPicture(400, 300, 0xFF11_2233), scale: 2)
        let loader = ContentLoader(source: FakeSource(windowShot: shot), options: CaptureOptions())
        let content = try await loader.original(of: selection(FakeSource.window.frame, window: FakeSource.window))
        #expect(content.isShaped && content.region.width == 400)
    }

    @Test func aClosedWindowComesFromTheFrozenPicture() async throws {
        let frames = try await FakeSource().capture([FakeSource.left], options: CaptureOptions())
        let content = try await loader.original(of: selection(FakeSource.window.frame, window: FakeSource.window, frames: frames))
        #expect(!content.isShaped && content.region.width == 400 && content.region.x == 100)
    }

    /// Whatever else is in the area can be seen in the frozen picture, but not in one of the window alone.
    @Test func aWindowAloneShowsNobodyElse() async throws {
        let frames = try await FakeSource().capture([FakeSource.left], options: CaptureOptions())
        let shot = WindowShot(picture: solidPicture(400, 300, 0xFF11_2233), scale: 2)
        var wanted = selection(FakeSource.window.frame, window: FakeSource.window, frames: frames)
        wanted.bundleID = "com.example.notes"
        wanted.apps = ["com.example.notes", "com.example.bank"]
        let alone = try await ContentLoader(source: FakeSource(windowShot: shot), options: CaptureOptions()).load(wanted)
        let frozen = try await loader.load(wanted)
        #expect(alone.apps == ["com.example.notes"] && frozen.apps == ["com.example.notes", "com.example.bank"])
    }

    @Test func marksAreInTheFinishedImage() async throws {
        let marks = MarkDocument()
        var style = markStyle(tool: .rectangle)
        style.fill = .solid
        style.color = 0x00FF00
        marks.begin(tool: .rectangle, style: style, at: MarkPoint(x: 60, y: 60))
        marks.drag(to: MarkPoint(x: 100, y: 90), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        #expect(marks.finish() != nil)
        var wanted = selection(CGRect(x: 40, y: 40, width: 100, height: 80))
        wanted.marks = marks
        let content = try await loader.load(wanted).finished()
        #expect(content.region.width == 200 && content.region.height == 160)
        // 80, 75 on the desktop is 40, 35 in the image.
        #expect(content.picture.color(x: 80, y: 70)! == (0, 255, 0))
        #expect(content.picture.color(x: 10, y: 10)! == (255, 0, 0))
        let original = try await loader.original(of: wanted)
        #expect(original.picture.color(x: original.region.x + 80, y: original.region.y + 70)! == (255, 0, 0))
    }

    @Test func savingNeverOverwrites() throws {
        let folder = TemporaryFolder()
        preferences[Key.saveFolder] = folder.url.path
        preferences[Key.fileNameTemplate] = "Shot {width}x{height}"
        let context = FileSaver.Context(date: Date(), appName: "Notes", width: 10, height: 20, kind: .selection)
        let saver = FileSaver(preferences)
        let first = try saver.save(Data([1]), format: .png, context: context)
        let second = try saver.save(Data([2]), format: .png, context: context)
        #expect(first.lastPathComponent == "Shot 10x20.png" && second.lastPathComponent == "Shot 10x20 2.png")
        #expect(try Data(contentsOf: first) == Data([1]))
        #expect(getxattr(first.path, "com.apple.metadata:kMDItemIsScreenCapture", nil, 0, 0, 0) > 0)
    }

    @Test func oneFolderPerApp() throws {
        let folder = TemporaryFolder()
        preferences[Key.saveFolder] = folder.url.path
        preferences[Key.folderPerApp] = true
        let context = FileSaver.Context(date: Date(), appName: "../Evil", width: 1, height: 1, kind: .window)
        let file = try FileSaver(preferences).save(Data([1]), format: .jpeg, context: context)
        #expect(file.deletingLastPathComponent().deletingLastPathComponent().standardizedFileURL == folder.url.standardizedFileURL)
        #expect(file.pathExtension == "jpg")
    }
}
