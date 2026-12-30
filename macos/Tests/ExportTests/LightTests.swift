import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import Export

@Suite struct LightTests {
    /// Remembers what it was asked for.
    private final class Notebook: ImageEncoding {
        let jobs = Mutex<[(place: CGRect?, hasLight: Bool, size: CGSize)]>([])

        func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data {
            jobs.withLock { $0.append((job.lightPlace, light != nil, picture.size)) }
            return Data()
        }

        func convert(_ image: Data, job: EncodeJob) async throws -> Data { Data() }
    }

    /// 60 by 40 points at two pixels per point, in the middle of a larger picture, and twice as bright as white.
    private func content() throws -> ImageContent {
        let space = try #require(CGColorSpace(name: CGColorSpace.extendedLinearSRGB))
        let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue | CGBitmapInfo.byteOrder16Little.rawValue
        let context = try #require(CGContext(data: nil, width: 200, height: 160, bitsPerComponent: 16, bytesPerRow: 0, space: space, bitmapInfo: info))
        context.setFillColor(try #require(CGColor(colorSpace: space, components: [2, 2, 2, 1])))
        context.fill(CGRect(x: 0, y: 0, width: 200, height: 160))
        let bitmap = try #require(Bitmap(width: 200, height: 160, colorSpace: CGColorSpace(name: CGColorSpace.displayP3)!))
        bitmap.write { bytes, stride in _ = memset(bytes, 0xFF, stride * 160) }
        let region = PixelRect(x: 40, y: 40, width: 120, height: 80), image = try #require(context.makeImage())
        let light = try #require(BrightPicture(image, region: region))
        return ImageContent(picture: bitmap, light: light, region: region, scale: 2, origin: CGPoint(x: 20, y: 20), display: 1)
    }

    @MainActor
    private func settings(_ format: ImageFormat, _ change: (Preferences) -> Void = { _ in }) -> ExportSettings {
        let name = "screenshot-tests-" + UUID().uuidString, preferences = Preferences(suite: name)
        defer { UserDefaults.standard.removePersistentDomain(forName: name) }
        preferences[Key.imageFormat] = format
        change(preferences)
        return ExportSettings(preferences, style: preferences[Key.outputStyle])
    }

    @Test func theFileLearnsWhereTheLightBelongs() async throws {
        let notebook = Notebook()
        let look = await settings(.heic) { preferences in
            preferences[Key.outputStyle] = .backdrop
            preferences[Key.backdropPadding] = 30
            preferences[Key.outputRatio] = .square
        }
        let exporter = ImageExporter(settings: look, encoder: notebook)
        _ = try await exporter.file(exporter.prepare(content()))
        let job = try #require(notebook.jobs.withLock { $0.first })
        // 60 pixels on each side, and 20 more above and below for the ratio.
        #expect(job.hasLight && job.size == CGSize(width: 240, height: 240) && job.place == CGRect(x: 60, y: 80, width: 120, height: 80))
    }

    @Test func whoeverWantsFewerPixelsStillHasIt() async throws {
        let notebook = Notebook()
        let look = await settings(.jpeg) { preferences in
            preferences[Key.outputStyle] = .plain
            preferences[Key.imageScale] = .single
        }
        let exporter = ImageExporter(settings: look, encoder: notebook)
        _ = try await exporter.file(exporter.prepare(content()))
        let job = try #require(notebook.jobs.withLock { $0.first })
        #expect(job.hasLight && job.size == CGSize(width: 60, height: 40) && job.place == CGRect(x: 0, y: 0, width: 60, height: 40))
    }

    @Test(arguments: [ImageFormat.avif, .webp, .tiff]) func otherFormatsHaveNoRoomForIt(format: ImageFormat) async throws {
        let notebook = Notebook()
        let exporter = ImageExporter(settings: await settings(format), encoder: notebook)
        _ = try await exporter.file(exporter.prepare(content()))
        #expect(notebook.jobs.withLock { $0.map(\.hasLight) } == [false])
    }

    private func document(_ tool: MarkTool) -> MarkDocument {
        let document = MarkDocument()
        document.begin(tool: tool, style: markStyle(tool: tool), at: MarkPoint(x: 30, y: 30))
        document.drag(to: MarkPoint(x: 60, y: 45), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        _ = document.finish()
        return document
    }

    /// What somebody has covered must not be there in any form.
    @Test func whatIsCoveredLeavesNoLight() throws {
        #expect(try content().flattened(document(.redaction)).light == nil)
        let drawn = try content().flattened(document(.arrow))
        #expect(drawn.light?.width == 120)
        #expect(try drawn.light !== content().light)
    }

    @Test func itStaysWithItsPicture() throws {
        let content = try content(), light = try #require(content.light)
        #expect(try content.cut().light === light && content.converted(to: #require(CGColorSpace(name: CGColorSpace.sRGB))).light === light)
        #expect(content.beginning.light == nil)
    }
}
