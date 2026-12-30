import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Export

@Suite struct EditedImageTests {
    private static let width = 120, height = 80

    /// 60 by 40 points at two pixels per point; red grows to the right, green downwards.
    private func content(isShaped: Bool = false) -> ImageContent {
        let bitmap = Bitmap(width: Self.width, height: Self.height, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)!
        bitmap.write { bytes, stride in
            for y in 0..<Self.height {
                let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
                for x in 0..<Self.width { row[x] = 0xFF00_0000 | UInt32(x * 2) << 16 | UInt32(y * 2) << 8 }
            }
        }
        return ImageContent(
            picture: bitmap, region: PixelRect(x: 0, y: 0, width: Self.width, height: Self.height), scale: 2, origin: .zero,
            isShaped: isShaped, display: 1)
    }

    /// Where a pixel of the result was in the original.
    private func source(_ content: ImageContent, _ x: Int, _ y: Int) -> [Int]? {
        content.picture.color(x: content.region.x + x, y: content.region.y + y).map { [Int($0.red) / 2, Int($0.green) / 2] }
    }

    private func document() -> MarkDocument { MarkDocument.forPicture(width: 60, height: 40) }

    @Test func anUntouchedPictureIsNotCopied() throws {
        let original = content(isShaped: true), result = try original.edited(with: document())
        #expect(result.picture === original.picture && result.isShaped)
    }

    @Test func turnsAndFlips() throws {
        let document = document()
        document.rotate()
        var result = try content(isShaped: true).edited(with: document)
        #expect(result.region.width == 80 && result.region.height == 120 && !result.isShaped)
        // What was at the bottom left is at the top left now.
        #expect(source(result, 0, 0) == [0, 79] && source(result, 79, 119) == [119, 0])
        document.flip()
        result = try content().edited(with: document)
        #expect(source(result, 0, 0) == [0, 0] && source(result, 79, 119) == [119, 79])
    }

    @Test func cropsToWholePixels() throws {
        let document = document()
        document.crop(area: MarkArea(x: 10, y: 5, width: 20, height: 15))
        let result = try content().edited(with: document)
        #expect(result.region.width == 40 && result.region.height == 30)
        #expect(source(result, 0, 0) == [20, 10] && source(result, 39, 29) == [59, 39])
        #expect(result.origin == CGPoint(x: 10, y: 5))
    }

    @Test func marksStayWhereTheyWereDrawn() throws {
        let document = document()
        var style = markStyle(tool: .redaction)
        style.redaction = .solid
        style.color = 0x0000FF
        document.begin(tool: .redaction, style: style, at: MarkPoint(x: 20, y: 10))
        document.drag(to: MarkPoint(x: 30, y: 20), modifiers: MarkModifiers(proportional: false, fromCenter: false))
        #expect(document.finish() != nil)
        document.crop(area: MarkArea(x: 10, y: 5, width: 40, height: 30))
        let result = try content().edited(with: document)
        // 25, 15 in the picture is 15, 10 in what is left of it, at two pixels per point.
        #expect(result.picture.color(x: result.region.x + 30, y: result.region.y + 20)! == (0, 0, 255))
        #expect(source(result, 0, 0) == [20, 10])
    }

    @Test func putsImagesTogether() throws {
        var small = content()
        small.region = PixelRect(x: 0, y: 0, width: 60, height: 20)
        let below = try ImageContent.combined([content(), small], isVertical: true)
        #expect(below.region.width == 120 && below.region.height == 100)
        #expect(below.picture.color(x: 5, y: 90)! == (0, 0, 0) && source(below, 30, 80) == [0, 0])
        let beside = try ImageContent.combined([content(), small], isVertical: false)
        #expect(beside.region.width == 180 && beside.region.height == 80)
        // Half as sharp means twice as large in pixels of the sharper one.
        var coarse = small
        coarse.scale = 1
        #expect(try ImageContent.combined([content(), coarse], isVertical: true).region.height == 120)
    }

    @Test func previewsAreSmall() async throws {
        let store = UserDefaultsSuite()
        let settings = await ExportSettings(store.preferences, style: .transparent)
        let exporter = ImageExporter(settings: settings, encoder: NoEncoder())
        let data = try await exporter.preview(of: content(), side: 100)
        let source = try #require(CGImageSourceCreateWithData(data as CFData, nil))
        let image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        #expect(max(image.width, image.height) <= 101 && max(image.width, image.height) >= 98)
    }
}

private struct NoEncoder: ImageEncoding {
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
    func convert(_ image: Data, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
}

/// Preferences that vanish with the test.
private final class UserDefaultsSuite {
    let name = "screenshot-tests-" + UUID().uuidString
    let preferences: Preferences

    init() { preferences = Preferences(suite: name) }
    deinit { UserDefaults.standard.removePersistentDomain(forName: name) }
}
