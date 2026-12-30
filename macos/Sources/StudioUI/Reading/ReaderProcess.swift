import Darwin
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization

/// Reads text in a process of its own that ends with the result. Studio cannot reach the reader service, which belongs
/// to the outer app, but it can start the program behind it. The pixels go there in a file without a name.
nonisolated struct ReaderProcess: TextReading {
    var program = AppPaths.reader

    @concurrent
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult {
        let region = PixelRect(
            x: Int(job.region.minX.rounded()), y: Int(job.region.minY.rounded()), width: Int(job.region.width.rounded()),
            height: Int(job.region.height.rounded()))
        var job = job
        job.region = CGRect(x: 0, y: 0, width: region.width, height: region.height)
        let order = try JSONEncoder().encode(ReadOrder(width: region.width, height: region.height, job: job))
        let pixels = try file(with: bitmap, region)
        try Task.checkCancellation()
        let run = Run(program, [ReadOrder.argument, String(decoding: order, as: UTF8.self)], input: pixels)
        let data = try await withTaskCancellationHandler { try await run.output() } onCancel: { run.stop() }
        // The error of the decoder would quote the text.
        guard let result = try? JSONDecoder().decode(ReadResult.self, from: data) else {
            throw ReadingError.service("unknown result")
        }
        return result
    }

    /// Nobody else can open it, and it is gone when both processes are done with it.
    private func file(with bitmap: Bitmap, _ region: PixelRect) throws -> FileHandle {
        let place = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        let descriptor = place.withUnsafeFileSystemRepresentation { path in
            path.map { Darwin.open($0, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0o600) } ?? -1
        }
        guard descriptor >= 0 else { throw ReadingError.service("no file") }
        let file = FileHandle(fileDescriptor: descriptor, closeOnDealloc: true)
        try FileManager.default.removeItem(at: place)
        try bitmap.read(region) { image in
            guard image.width == region.width, image.height == region.height else { throw ReadingError.service("no such region") }
            let row = image.width * 4, rows = max(1, 4_194_304 / row)
            // In parts of a few megabytes, row by row without what the memory has between them.
            var part = Data(capacity: rows * row)
            for line in 0..<image.height {
                part.append((image.data + line * image.stride).assumingMemoryBound(to: UInt8.self), count: row)
                if part.count >= rows * row || line == image.height - 1 {
                    try file.write(contentsOf: part)
                    part.removeAll(keepingCapacity: true)
                }
            }
        }
        try file.seek(toOffset: 0)
        return file
    }
}

/// One run of a program, from its start until it has said everything.
private nonisolated final class Run: @unchecked Sendable {
    private let process = Process()
    private let pipe = Pipe()

    init(_ program: URL, _ arguments: [String], input: FileHandle) {
        process.executableURL = program
        process.arguments = arguments
        process.standardInput = input
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
    }

    func output() async throws -> Data {
        try await withCheckedThrowingContinuation { waiting in
            let data = Mutex(Data()), both = DispatchGroup()
            both.enter()
            // The system has another way to wait for the end, but sometimes that goes on forever although the end has come.
            process.terminationHandler = { _ in both.leave() }
            do {
                try process.run()
            } catch {
                process.terminationHandler = nil
                both.leave()
                return waiting.resume(throwing: ReadingError.service("no reader"))
            }
            // Reading blocks a thread, which must not be one of those that tasks share.
            DispatchQueue.global(qos: .userInitiated).async(group: both) { [self] in
                let read = (try? pipe.fileHandleForReading.readToEnd()) ?? Data()
                data.withLock { $0 = read }
            }
            both.notify(queue: .global(qos: .userInitiated)) { [self] in
                let wasStopped = process.terminationReason == .uncaughtSignal && process.terminationStatus == SIGTERM
                if process.terminationStatus == 0 {
                    waiting.resume(returning: data.withLock { $0 })
                } else {
                    waiting.resume(throwing: wasStopped ? CancellationError() : ReadingError.service("exit \(process.terminationStatus)"))
                }
            }
        }
    }

    func stop() { if process.isRunning { process.terminate() } }
}
