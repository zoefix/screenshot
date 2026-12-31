import CoreGraphics
import Darwin
import Foundation
import ScreenshotKit

/// Reads one picture and ends. A service belongs to the app that it is in, and Studio is an app of its own inside of the
/// other one. So it starts the same program itself, and the memory comes back all the same.
public enum SingleRead {
    /// Returns when the program was started as a service.
    public static func runIfAsked(_ arguments: [String] = CommandLine.arguments) {
        guard arguments.count == 3, arguments[1] == ReadOrder.argument else { return }
        // Libraries of the system print something now and then, which must not get into the result.
        let output = FileHandle(fileDescriptor: dup(STDOUT_FILENO), closeOnDealloc: false)
        dup2(STDERR_FILENO, STDOUT_FILENO)
        // Nobody is left to get the result when the one who asked has quit.
        let parent = DispatchSource.makeProcessSource(identifier: getppid(), eventMask: .exit, queue: .global())
        parent.setEventHandler { exit(EXIT_FAILURE) }
        parent.activate()
        Task(priority: .userInitiated) {
            do {
                let order = try order(from: arguments[2])
                let result = try await ImageReader.read(picture(of: order).surface, job: order.job)
                try output.write(contentsOf: JSONEncoder().encode(result))
                exit(EXIT_SUCCESS)
            } catch {
                try? FileHandle.standardError.write(contentsOf: Data(ReaderError.reason(for: error).utf8))
                exit(EXIT_FAILURE)
            }
        }
        dispatchMain()
    }

    static func order(from text: String) throws -> ReadOrder {
        guard let order = try? JSONDecoder().decode(ReadOrder.self, from: Data(text.utf8)) else { throw ReaderError.badInput }
        return order
    }

    /// Takes the pixels out of the file that was given in place of the keyboard.
    static func picture(of order: ReadOrder, from file: Int32 = STDIN_FILENO) throws -> Bitmap {
        let sides = 1...CheckedJob.longestSide
        var status = stat()
        guard sides.contains(order.width), sides.contains(order.height), CGFloat(order.width * order.height) <= CheckedJob.mostPixels,
              fstat(file, &status) == 0, status.st_mode & S_IFMT == S_IFREG, status.st_size == order.width * order.height * 4,
              let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = Bitmap(width: order.width, height: order.height, colorSpace: sRGB)
        else { throw ReaderError.badInput }
        let length = Int(status.st_size), row = order.width * 4
        guard let pixels = mmap(nil, length, PROT_READ, MAP_PRIVATE, file, 0), pixels != MAP_FAILED else { throw ReaderError.failed }
        defer { munmap(pixels, length) }
        picture.write { bytes, stride in
            for line in 0..<order.height { memcpy(bytes + line * stride, pixels + line * row, row) }
        }
        return picture
    }
}
