import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Export

/// What is around an image in the file: the shape of everything, the line of text, and pictures behind it.
@Suite struct FinishedLookTests {
    private static let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
    private let room = Room()

    /// Red, 200 by 100 points at two pixels per point.
    private var content: ImageContent {
        get throws {
            let region = PixelRect(x: 0, y: 0, width: 400, height: 200)
            return ImageContent(picture: try picture(400, 200, 0xFFFF_0000), region: region, scale: 2, origin: .zero, display: 1)
        }
    }

    private func picture(_ width: Int, _ height: Int, _ color: UInt32) throws -> Bitmap {
        let picture = try #require(Bitmap(width: width, height: height, colorSpace: Self.sRGB))
        picture.write { bytes, stride in
            for y in 0..<height { (bytes + y * stride).assumingMemoryBound(to: UInt32.self).update(repeating: color, count: width) }
        }
        return picture
    }

    private func exporter(_ look: OutputLook, _ format: ImageFormat = .png, _ encoder: any ImageEncoding = NoEncoder()) async -> ImageExporter {
        var settings = await ExportSettings(room.preferences, style: .backdrop)
        settings.look = look
        settings.format = format
        return ImageExporter(settings: settings, encoder: encoder, backdrops: room.pictures)
    }

    private func decoded(_ data: Data) throws -> Bitmap {
        let file = room.folder.appending(path: UUID().uuidString)
        try data.write(to: file)
        return try StoredImage.load(file, scale: 1).picture
    }

    /// The rows in which two pictures of the same size differ.
    private func differences(_ one: Bitmap, _ other: Bitmap) -> [Int] {
        one.read { one -> [Int] in
            other.read { other -> [Int] in
                (0..<one.height).filter { row in
                    memcmp(one.data + row * one.stride, other.data + row * other.stride, one.width * 4) != 0
                }
            }
        }
    }

    private var paper: OutputLook { OutputLook(backdrop: Backdrop(.paper, solid: ""), padding: .init(all: 40)) }

    @Test func theFileHasTheRatio() async throws {
        var look = paper
        look.ratio = 1
        let image = try decoded(try await exporter(look).png(content))
        #expect(image.width == 560 && image.height == 560)
        #expect(image.color(x: 280, y: 280)! == (255, 0, 0) && image.color(x: 80, y: 180)! == (255, 0, 0))
        #expect(image.color(x: 280, y: 179)!.green > 200 && image.color(x: 280, y: 380)!.green > 200, "in the middle")
    }

    /// However little room there is, the shadow has faded away where the file ends.
    @Test(arguments: [(0.0, 400, 200), (2, 408, 208), (14, 456, 256), (28, 512, 312), (56, 624, 424)])
    func nothingCutsTheShadowOff(points: Double, width: Int, height: Int) async throws {
        room.preferences[Key.shadowRoom] = points
        let look = OutputLook(preferences: room.preferences, style: .transparent), image = try decoded(try await exporter(look).png(content))
        #expect(image.width == width && image.height == height)
        guard points > 0 else { return }
        let edge = image.read { image -> [UInt8] in
            func opacity(_ x: Int, _ y: Int) -> UInt8 { image.data.load(fromByteOffset: y * image.stride + x * 4 + 3, as: UInt8.self) }
            return (0..<width).flatMap { [opacity($0, 0), opacity($0, height - 1)] } + (0..<height).flatMap { [opacity(0, $0), opacity(width - 1, $0)] }
        }
        #expect(edge.allSatisfy { $0 <= 2 })
        let below = height - Int((look.padding.bottom * 2).rounded())
        let strongest = image.read { $0.data.load(fromByteOffset: below * $0.stride + width / 2 * 4 + 3, as: UInt8.self) }
        #expect((60...160).contains(strongest), "right below the image")
    }

    @Test func theLineOfTextIsInEveryFile() async throws {
        var look = paper
        look.watermark = "Aurora"
        let with = try decoded(try await exporter(look).png(content)), without = try decoded(try await exporter(paper).png(content))
        let rows = differences(with, without)
        #expect((rows.first ?? 0) >= 280 && (rows.last ?? 0) < 360 && rows.count > 10)
        // Encoders of other formats get the same.
        let catcher = Catcher()
        _ = try await exporter(look, .jpeg, catcher).file(content)
        let caught = try #require(await catcher.picture)
        #expect(caught.width == with.width && caught.height == with.height && differences(caught, with).isEmpty)
    }

    @Test func aSmallVersionHasTheSameShape() async throws {
        var look = paper
        look.ratio = 9.0 / 16
        look.watermark = "Aurora"
        let small = try decoded(try await exporter(look).preview(of: content, side: 160))
        #expect((158...161).contains(small.height) && (88...92).contains(small.width))
    }

    @Test func aPictureOfTheUserLiesBehindTheImage() async throws {
        let id = UUID().uuidString, blue = try picture(300, 300, 0xFF00_00FF)
        try room.pictures.add(blue.read { try PixelCore.png($0) }, as: id)
        var look = paper
        look.backdrop = .picture(id)
        let image = try decoded(try await exporter(look).png(content))
        #expect(image.color(x: 5, y: 5)! == (0, 0, 255) && image.color(x: 280, y: 180)! == (255, 0, 0))
        // As soon as the picture is gone.
        room.pictures.clean(keeping: [], olderThan: -5)
        let other = try decoded(try await exporter(look).png(content))
        #expect(other.color(x: 5, y: 5)! == (0x3A, 0x3D, 0x46))
    }

    @Test func whatCanBeSeenThroughLiesOnWhite() async throws {
        let id = UUID().uuidString, glass = try picture(300, 300, 0x8000_0080)
        try room.pictures.add(glass.read { try PixelCore.png($0) }, as: id)
        let loaded = await Wallpaper.picture(for: .picture(id), on: 1, covering: (100, 40), colorSpace: Self.sRGB, from: room.pictures)
        let picture = try #require(loaded)
        #expect(picture.width == 100 && picture.height == 100, "no larger than it has to be")
        let opacity = picture.read { $0.data.load(fromByteOffset: 3, as: UInt8.self) }, color = try #require(picture.color(x: 50, y: 50))
        #expect(opacity == 255 && abs(Int(color.red) - 127) <= 2 && color.blue >= 253)
        #expect(await Wallpaper.picture(for: Backdrop(.dawn, solid: ""), on: 1, covering: (9, 9), colorSpace: Self.sRGB) == nil)
    }
}

private struct NoEncoder: ImageEncoding {
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
    func convert(_ image: Data, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
}

/// Keeps what it should have written.
private actor Catcher: ImageEncoding {
    private(set) var picture: Bitmap?

    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data {
        self.picture = picture
        return Data()
    }

    func convert(_ image: Data, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
}

/// Preferences and a folder that vanish with the test.
private final class Room {
    let preferences: Preferences
    let folder = FileManager.default.temporaryDirectory.appending(path: "export-tests-" + UUID().uuidString, directoryHint: .isDirectory)
    var pictures: BackdropPictures { BackdropPictures(folder: folder) }
    private let suite = "screenshot-tests-" + UUID().uuidString

    init() {
        preferences = Preferences(suite: suite)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    deinit {
        UserDefaults.standard.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: folder)
    }
}
