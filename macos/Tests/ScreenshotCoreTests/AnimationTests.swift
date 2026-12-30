import CoreGraphics
import Foundation
import ImageIO
import ScreenshotCore
import Testing

@Suite struct AnimationTests {
    private let width = 64, height = 48

    /// A box that moves over white paper.
    private func picture(_ index: Int) -> Bitmap {
        var picture = Bitmap(width: width, height: height, color: [255, 255, 255, 255])
        picture.fill(PixelRect(x: 4 + index * 8, y: 10, width: 12, height: 20), [255, 122, 0, 255])
        return picture
    }

    private func animation(_ format: AnimationEncoder.Format) throws -> Data {
        var file = Data()
        let encoder = try AnimationEncoder(format, width: width, height: height, quality: 1) { bytes in
            file.append(contentsOf: bytes)
            return true
        }
        for index in 0..<4 { try picture(index).read { try encoder.add($0, milliseconds: 80) } }
        try encoder.finish()
        return file
    }

    @Test(arguments: [AnimationEncoder.Format.gif, .webp, .apng])
    func theSystemReadsEveryFormat(format: AnimationEncoder.Format) throws {
        let type = switch format {
        case .gif: "com.compuserve.gif"
        case .webp: "org.webmproject.webp"
        case .apng: "public.png"
        }
        let file = try animation(format)
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        #expect(CGImageSourceGetType(source) as String? == type)
        #expect(CGImageSourceGetCount(source) == 4)
        for index in 0..<4 {
            let image = try #require(CGImageSourceCreateImageAtIndex(source, index, nil))
            #expect(try Bitmap(image) == picture(index), "picture \(index)")
        }
    }

    @Test func aGIFSaysHowLongEveryPictureStays() throws {
        let file = try animation(.gif)
        let source = try #require(CGImageSourceCreateWithData(file as CFData, nil))
        let everything = CGImageSourceCopyProperties(source, nil) as? [CFString: Any]
        let whole = try #require(everything?[kCGImagePropertyGIFDictionary] as? [CFString: Any])
        #expect(whole[kCGImagePropertyGIFLoopCount] as? Int == 0, "it repeats forever")
        for index in 0..<4 {
            let properties = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any]
            let frame = try #require(properties?[kCGImagePropertyGIFDictionary] as? [CFString: Any])
            let seconds = try #require(frame[kCGImagePropertyGIFUnclampedDelayTime] as? Double)
            #expect(abs(seconds - 0.08) < 0.001)
        }
    }

    @Test(arguments: [AnimationEncoder.Format.gif, .webp, .apng])
    func endsWhenNobodyTakesTheBytes(format: AnimationEncoder.Format) throws {
        var calls = 0
        let encoder = try AnimationEncoder(format, width: width, height: height, quality: 0.8) { _ in
            calls += 1
            return false
        }
        try? picture(0).read { try encoder.add($0, milliseconds: 80) }
        #expect(throws: CoreError.encodingFailed) { try encoder.finish() }
        #expect(throws: CoreError.encodingFailed) { try picture(1).read { try encoder.add($0, milliseconds: 80) } }
        #expect(calls == 1, "nobody is asked again")
    }

    @Test func refusesNonsense() throws {
        let sizes: [(width: Int, height: Int, quality: Double)] = [
            (0, 48, 0.5), (64, -1, 0.5), (70_000, 48, 0.5), (.max, .max, 0.5),
            (64, 48, -0.1), (64, 48, 1.1), (64, 48, .nan),
        ]
        for (width, height, quality) in sizes {
            #expect(throws: CoreError.invalidArgument, "\(width) × \(height), \(quality)") {
                try AnimationEncoder(.gif, width: width, height: height, quality: quality) { _ in true }
            }
        }

        let encoder = try AnimationEncoder(.gif, width: width, height: height, quality: 0.5) { _ in true }
        #expect(throws: CoreError.invalidArgument, "time does not go back") {
            try picture(0).read { try encoder.add($0, milliseconds: -1) }
        }
        #expect(throws: CoreError.invalidArgument, "of another size") {
            try Bitmap(width: 9, height: 9).read { try encoder.add($0, milliseconds: 80) }
        }
        try picture(0).read { try encoder.add($0, milliseconds: 80) }
        try encoder.finish()
        #expect(throws: CoreError.invalidArgument, "nothing comes after the end") {
            try picture(1).read { try encoder.add($0, milliseconds: 80) }
        }

        let empty = try AnimationEncoder(.apng, width: width, height: height, quality: 0.5) { _ in true }
        #expect(throws: CoreError.invalidArgument, "there is no picture") { try empty.finish() }
    }
}

private extension Bitmap {
    /// What the system draws.
    init(_ image: CGImage) throws {
        self.init(width: image.width, height: image.height)
        let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
        try bytes.withUnsafeMutableBytes { bytes in
            let context = try #require(CGContext(
                data: bytes.baseAddress, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: image.width * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue))
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        }
    }
}
