import AVFoundation
import CoreGraphics
import CoreVideo
import Foundation
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import MovieKit

struct PictureStageTests {
    private static let look = OutputLook(
        cornerRadius: 16, shadow: .system, backdrop: .gradient([.init(0, RGB(hex: 0x2040C0))], angle: 0), padding: .init(all: 30))

    /// All of it in one color.
    private func makePicture(_ width: Int, _ height: Int, _ color: UInt32) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_32BGRA, [kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary] as CFDictionary, &made)
        let picture = try #require(made)
        CVPixelBufferLockBaseAddress(picture, [])
        defer { CVPixelBufferUnlockBaseAddress(picture, []) }
        for y in 0..<height {
            let row = (CVPixelBufferGetBaseAddress(picture)! + y * CVPixelBufferGetBytesPerRow(picture)).assumingMemoryBound(to: UInt32.self)
            for x in 0..<width { row[x] = 0xFF00_0000 | color }
        }
        return picture
    }

    private func color(_ picture: CVPixelBuffer, _ x: Int, _ y: Int) -> UInt32 {
        CVPixelBufferLockBaseAddress(picture, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(picture, .readOnly) }
        return (CVPixelBufferGetBaseAddress(picture)! + y * CVPixelBufferGetBytesPerRow(picture)).assumingMemoryBound(to: UInt32.self)[x]
    }

    @Test func putsThePictureOnItsBackdrop() throws {
        let size = PictureStage.size(of: (400, 300), Self.look, scale: 2)
        #expect(size.width == 520 && size.height == 420)
        let stage = try PictureStage(picture: (400, 300), crop: nil, look: Self.look, scale: 2, wallpaper: nil, size: size, isOpaque: true)
        let result = try stage.staged(makePicture(400, 300, 0xF0A010))
        #expect(CVPixelBufferGetWidth(result) == 520 && CVPixelBufferGetHeight(result) == 420)
        #expect(color(result, 1, 1) == 0xFF2040C0, "the backdrop")
        #expect(color(result, 260, 210) == 0xFFF0A010, "the picture")
        #expect(color(result, 60, 210) == 0xFFF0A010 && color(result, 459, 210) == 0xFFF0A010, "up to its edges")
        // The corner is cut off, and what shows there is darker than the backdrop, but never darker than its shadow.
        let corner = color(result, 60, 60)
        #expect(corner & 0xFF > 0x40 && corner & 0xFF <= 0xC0 && corner >> 16 & 0xFF < 0x40)
        // The next picture is as good as the first one.
        #expect(color(try stage.staged(makePicture(400, 300, 0x00FF00)), 260, 210) == 0xFF00FF00)
    }

    @Test func thePictureStaysInTheMiddleOfAnyRatio() throws {
        var look = Self.look
        look.ratio = 9.0 / 16
        let size = PictureStage.size(of: (400, 300), look, scale: 2)
        #expect(size.width == 520 && size.height == 924)
        let stage = try PictureStage(picture: (400, 300), crop: nil, look: look, scale: 2, wallpaper: nil, size: size, isOpaque: true)
        let result = try stage.staged(makePicture(400, 300, 0xF0A010))
        #expect(CVPixelBufferGetHeight(result) == 924 && color(result, 260, 462) == 0xFFF0A010)
        #expect(color(result, 260, 312) == 0xFFF0A010 && color(result, 260, 611) == 0xFFF0A010)
        #expect(color(result, 260, 311) != 0xFFF0A010 && color(result, 260, 612) != 0xFFF0A010)
    }

    @Test func theLineOfTextIsBelowEveryPicture() throws {
        func staged(_ text: String?, _ shade: UInt32) throws -> CVPixelBuffer {
            var look = Self.look
            look.watermark = text
            let stage = try PictureStage(picture: (400, 300), crop: nil, look: look, scale: 2, wallpaper: nil, size: (520, 420), isOpaque: true)
            _ = try stage.staged(makePicture(400, 300, 0))
            return try stage.staged(makePicture(400, 300, shade))
        }
        let with = try staged("Aurora", 0xF0A010), without = try staged(nil, 0xF0A010)
        let rows = (0..<420).filter { y in (0..<520).contains { x in color(with, x, y) != color(without, x, y) } }
        #expect(rows.count > 8 && (rows.first ?? 0) >= 360)
    }

    @Test func aPictureOfTheUserIsAsGoodAsTheWallpaper() throws {
        let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB)), behind = try #require(Bitmap(width: 52, height: 42, colorSpace: sRGB))
        _ = behind.write { bytes, stride in memset(bytes, 0xFF, stride * 42) }
        for backdrop in [Backdrop.wallpaper, .picture(UUID().uuidString)] {
            var look = Self.look
            look.shadow = nil
            look.backdrop = backdrop
            func corner(_ wallpaper: Bitmap?) throws -> UInt32 {
                let stage = try PictureStage(
                    picture: (400, 300), crop: nil, look: look, scale: 2, wallpaper: wallpaper, size: (520, 420), isOpaque: true)
                return color(try stage.staged(makePicture(400, 300, 0)), 3, 3)
            }
            #expect(try corner(behind) == 0xFFFFFFFF && corner(nil) == 0xFF3A3D46)
        }
    }

    @Test func roundCornersHaveNoDarkEdge() throws {
        var look = Self.look
        look.shadow = nil
        look.backdrop = .gradient([.init(0, RGB(hex: 0xFFFFFF))], angle: 0)
        let stage = try PictureStage(picture: (200, 200), crop: nil, look: look, scale: 2, wallpaper: nil, size: (320, 320), isOpaque: true)
        let result = try stage.staged(makePicture(200, 200, 0xFFFFFF))
        for y in 50..<110 { for x in 50..<110 { #expect(color(result, x, y) & 0xFFFFFF >= 0xFEFEFE, "\(x), \(y)") } }
    }

    @Test func leavesEverythingAroundItTransparent() throws {
        let look = OutputLook(cornerRadius: 16, padding: .init(all: 10))
        func corner(isOpaque: Bool) throws -> UInt32 {
            let stage = try PictureStage(picture: (100, 100), crop: nil, look: look, scale: 1, wallpaper: nil, size: (120, 120), isOpaque: isOpaque)
            return color(try stage.staged(makePicture(100, 100, 0x123456)), 2, 2)
        }
        #expect(try corner(isOpaque: false) == 0 && corner(isOpaque: true) == 0xFFFFFFFF)
    }

    @Test(arguments: [(1, 520, 420), (2, 260, 210), (3, 174, 140), (4, 130, 106)]) func fitsIntoAnySize(part: Int, width: Int, height: Int) throws {
        let stage = try PictureStage(picture: (400, 300), crop: nil, look: Self.look, scale: 2, wallpaper: nil, size: (width, height), isOpaque: true)
        let result = try stage.staged(makePicture(400, 300, 0xF0A010))
        #expect(CVPixelBufferGetWidth(result) == width && CVPixelBufferGetHeight(result) == height)
        #expect(color(result, width / 2, height / 2) == 0xFFF0A010 && color(result, width - 1, height - 1) >> 24 == 0xFF)
    }

    @Test func aLookGoesIntoEveryFormat() async throws {
        let folder = try TemporaryFolder(), movie = try await folder.movie(seconds: 1, width: 320, height: 200)
        for format in MovieJob.Format.allCases where !format.isSound {
            for backdrop in [Self.look.backdrop, nil] {
                var job = MovieJob(format: format, framesPerSecond: format.isAnimation ? 5 : nil, look: Self.look, scale: 1)
                job.look?.backdrop = backdrop
                let file = folder.url.appending(path: "\(UUID().uuidString).\(format.fileExtension)")
                try await MovieExporter.export(movie, job, to: file)
                guard !format.isAnimation else {
                    #expect(try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0 > 1000)
                    continue
                }
                let track = try #require(try await AVURLAsset(url: file).loadTracks(withMediaType: .video).first)
                let size = try await track.load(.naturalSize), description = try #require(try await track.load(.formatDescriptions).first)
                #expect(size == CGSize(width: 380, height: 260), "\(format)")
                let expected: CMFormatDescription.MediaSubType = switch format {
                case .h264: .h264
                case .hevc, .mov: .hevc
                default: backdrop == nil ? .proRes4444 : .proRes422
                }
                #expect(description.mediaSubType == expected, "\(format), \(description.mediaSubType)")
                guard format == .mov else { continue }
                let hasAlpha = description.extensions[.containsAlphaChannel] != nil
                #expect(hasAlpha == (backdrop == nil))
            }
        }
    }

    @Test(arguments: [MovieJob.Format.h264, .hevc, .mov, .proRes]) func theColorsStay(format: MovieJob.Format) async throws {
        let folder = try TemporaryFolder(), movie = try await folder.movie(seconds: 1, width: 320, height: 200)
        let file = folder.url.appending(path: "colors.\(format.fileExtension)"), look = OutputLook(backdrop: .gradient([.init(0, RGB(hex: 0xE08030))], angle: 0), padding: .init(all: 40))
        try await MovieExporter.export(movie, MovieJob(format: format, look: look, scale: 1), to: file)
        let image = try await MovieExporter.picture(of: file, at: 0.5, fitting: CGSize(width: 400, height: 280)), sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        let result = try #require(Bitmap(width: image.width, height: image.height, colorSpace: sRGB))
        result.write { bytes, stride in
            CGContext(
                data: bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB, bitmapInfo: Bitmap.info.rawValue
            )?.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        }
        let backdrop = try #require(result.color(x: 10, y: 10)), black = try #require(result.color(x: 300, y: 140))
        #expect(abs(Int(backdrop.red) - 0xE0) < 8 && abs(Int(backdrop.green) - 0x80) < 8 && abs(Int(backdrop.blue) - 0x30) < 8, "\(backdrop)")
        #expect(black.red < 8 && black.green < 8 && black.blue < 8, "\(black)")
    }

    @Test func writesTheSoundAsItIs() async throws {
        let folder = try TemporaryFolder(), movie = try await folder.movie(seconds: 1), file = folder.url.appending(path: "sound.wav")
        try await MovieExporter.export(movie, MovieJob(format: .wav), to: file)
        let track = try #require(try await AVURLAsset(url: file).loadTracks(withMediaType: .audio).first)
        #expect(try await track.load(.formatDescriptions).first?.mediaSubType == .linearPCM)
        #expect(abs(try await track.load(.timeRange).duration.seconds - 1) < 0.05)
    }
}
