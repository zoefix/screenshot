import CoreGraphics
import Foundation
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct SingleReadTests {
    private let job = ReadJob(region: CGRect(x: 0, y: 0, width: 3, height: 2), scale: 2)

    private func file(_ bytes: [UInt8]) throws -> FileHandle {
        let place = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try Data(bytes).write(to: place)
        defer { try? FileManager.default.removeItem(at: place) }
        return try FileHandle(forReadingFrom: place)
    }

    @Test func takesThePixelsOutOfAFile() throws {
        let file = try file((0..<24).map { UInt8($0) })
        let picture = try SingleRead.picture(of: ReadOrder(width: 3, height: 2, job: job), from: file.fileDescriptor)
        #expect(picture.width == 3 && picture.height == 2)
        let last = picture.read { $0.data.load(fromByteOffset: $0.stride + 8, as: UInt32.self) }
        #expect(last == 0x1716_1514)
    }

    @Test func refusesAFileOfAnotherSize() throws {
        let file = try file([UInt8](repeating: 0, count: 23))
        for (width, height) in [(3, 2), (0, 2), (3, -2), (70_000, 1), (65_000, 65_000)] {
            #expect(throws: ReaderError.badInput) {
                try SingleRead.picture(of: ReadOrder(width: width, height: height, job: job), from: file.fileDescriptor)
            }
        }
    }

    @Test func refusesWhatIsNoFile() {
        let pipe = Pipe()
        #expect(throws: ReaderError.badInput) {
            try SingleRead.picture(of: ReadOrder(width: 3, height: 2, job: job), from: pipe.fileHandleForReading.fileDescriptor)
        }
    }

    @Test func understandsTheOrder() throws {
        let order = try JSONEncoder().encode(ReadOrder(width: 3, height: 2, job: job))
        #expect(try SingleRead.order(from: String(decoding: order, as: UTF8.self)).job == job)
        #expect(throws: ReaderError.badInput) { try SingleRead.order(from: "{}") }
    }
}
