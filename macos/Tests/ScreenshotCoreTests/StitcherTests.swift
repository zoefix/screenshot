import Foundation
import ScreenshotCore
import Testing

@Suite struct StitcherTests {
    private let width = 90, height = 160

    /// Each line has a color of its own.
    private func page(_ lines: Int) -> Bitmap {
        var page = Bitmap(width: width, height: lines)
        page.bytes = (0..<lines).flatMap { line -> [UInt8] in
            let color: [UInt8] = [UInt8(truncatingIfNeeded: line &* 37), UInt8(truncatingIfNeeded: line / 3), 90, 255]
            return (0..<width).flatMap { _ in color }
        }
        return page
    }

    private func view(_ page: Bitmap, from line: Int) -> Bitmap {
        var view = Bitmap(width: width, height: height)
        view.bytes = Array(page.bytes[line * width * 4..<(line + height) * width * 4])
        return view
    }

    private func stitcher(isHorizontal: Bool = false) throws -> Stitcher {
        let file = EmptyFile()
        let size = isHorizontal ? (height, width) : (width, height)
        let stitcher = try Stitcher(
            file: file.url, width: size.0, height: size.1, isHorizontal: isHorizontal, scale: 1)
        #expect(!FileManager.default.fileExists(atPath: file.url.path), "nobody else can get at the pixels")
        return stitcher
    }

    @Test func putsPicturesTogether() throws {
        let page = page(500), stitcher = try stitcher()
        let expected: [(position: Int, result: Stitcher.Result, length: Int)] = [
            (0, .appended, 160), (50, .appended, 210), (50, .unchanged, 210), (20, .unchanged, 210), (340, .lost, 210),
            (110, .appended, 270),
        ]
        for (position, result, length) in expected {
            let step = try view(page, from: position).read { try stitcher.add($0) }
            #expect(step.result == result && step.length == length, "at \(position)")
            #expect(result == .lost || step.position == position)
            #expect(try stitcher.read { $0.height } == length, "it is complete at any time")
        }
        var whole = Bitmap(width: width, height: 270)
        whole.bytes = Array(page.bytes[..<(270 * width * 4)])
        #expect(try stitcher.read { Bitmap($0) } == whole)
    }

    @Test func lendsTheResultAsOftenAsNecessary() throws {
        let page = page(400), stitcher = try stitcher()
        _ = try view(page, from: 0).read { try stitcher.add($0) }
        let first = try stitcher.finish { Bitmap($0) }, second = try stitcher.finish { Bitmap($0) }
        #expect(first == view(page, from: 0) && second == first)
        #expect(throws: CoreError.invalidArgument, "nothing comes after the end") {
            try view(page, from: 40).read { try stitcher.add($0) }
        }
        #expect(try stitcher.finish { $0.height } == height)
    }

    @Test func worksSideways() throws {
        let page = page(400), stitcher = try stitcher(isHorizontal: true)
        for position in [0, 70, 140, 240] {
            let step = try view(page, from: position).turned().read { try stitcher.add($0) }
            #expect(step.result == .appended && step.position == position)
        }
        #expect(try stitcher.finish { Bitmap($0) } == page.turned())
    }

    @Test func refusesNonsense() throws {
        let missing = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        #expect(throws: CoreError.invalidArgument) {
            try Stitcher(file: missing, width: 90, height: 90, isHorizontal: false, scale: 1)
        }
        let sizes: [(Int, Int, Double)] = [(0, 90, 1), (90, -1, 1), (90, 90, .nan), (.max, .max, 1)]
        for (width, height, scale) in sizes {
            let file = EmptyFile()
            #expect(throws: CoreError.invalidArgument) {
                try Stitcher(file: file.url, width: width, height: height, isHorizontal: false, scale: scale)
            }
        }
        let stitcher = try stitcher()
        #expect(throws: CoreError.invalidArgument, "there is no picture yet") { try stitcher.read { $0.height } }
        #expect(throws: CoreError.invalidArgument, "of another size") {
            try page(100).read { try stitcher.add($0) }
        }
    }
}

/// An empty file that is gone after the test, whatever happens.
private final class EmptyFile {
    let url = FileManager.default.temporaryDirectory.appending(path: "screenshot-tests-" + UUID().uuidString)

    init() { FileManager.default.createFile(atPath: url.path, contents: nil) }
    deinit { try? FileManager.default.removeItem(at: url) }
}

private extension Bitmap {
    /// A copy of borrowed pixels.
    init(_ image: PixelImage) {
        self.init(width: image.width, height: image.height)
        bytes = (0..<image.height).flatMap { row -> [UInt8] in
            Array(UnsafeRawBufferPointer(start: image.data + row * image.stride, count: image.width * 4))
        }
    }

    /// Rows and columns exchanged.
    func turned() -> Bitmap {
        var turned = Bitmap(width: height, height: width)
        turned.bytes = (0..<width).flatMap { x -> [UInt8] in (0..<height).flatMap { y -> [UInt8] in self[x, y] } }
        return turned
    }
}
