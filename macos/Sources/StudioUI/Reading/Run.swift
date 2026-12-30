import Foundation
import ScreenshotKit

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
        do {
            try process.run()
        } catch {
            throw ReadingError.service("no program")
        }
        return try await withCheckedThrowingContinuation { waiting in
            // Waiting blocks a thread, which must not be one of those that tasks share.
            DispatchQueue.global(qos: .userInitiated).async { [self] in
                let data = (try? pipe.fileHandleForReading.readToEnd()) ?? Data()
                process.waitUntilExit()
                if process.terminationStatus == 0 {
                    waiting.resume(returning: data)
                } else {
                    let wasStopped = process.terminationReason == .uncaughtSignal && process.terminationStatus == SIGTERM
                    waiting.resume(throwing: wasStopped ? CancellationError() : ReadingError.service("exit \(process.terminationStatus)"))
                }
            }
        }
    }

    func stop() { if process.isRunning { process.terminate() } }
}
