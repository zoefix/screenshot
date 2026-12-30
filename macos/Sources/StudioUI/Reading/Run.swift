import Foundation
import ScreenshotKit
import Synchronization

/// One run of a program, from its start until it has said everything.
nonisolated final class Run: @unchecked Sendable {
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
                return waiting.resume(throwing: ReadingError.service("no program"))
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
