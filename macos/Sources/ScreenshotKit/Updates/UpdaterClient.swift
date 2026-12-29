import Foundation
import os
import Synchronization

/// Runs `screenshot-updater`, which does all networking and installing in a process of its own, and passes on what it
/// reports. Every stream ends with a result, even when the helper is missing or dies.
public struct UpdaterClient: Sendable {
    private let executable: URL

    public init(executable: URL = AppPaths.updater) {
        self.executable = executable
    }

    public func check() -> AsyncStream<UpdateEvent> {
        run(["check"])
    }

    public func install(_ release: ReleaseInfo) -> AsyncStream<UpdateEvent> {
        // The helper has no use for the notes, and they may be too long for a command line.
        var release = release
        release.notes = ""
        let description = (try? JSONEncoder().encode(release)) ?? Data()
        return run(["install", "--release", String(decoding: description, as: UTF8.self)])
    }

    private func run(_ arguments: [String]) -> AsyncStream<UpdateEvent> {
        AsyncStream { events in
            UpdaterRun(events).start(executable, arguments)
        }
    }
}

extension UpdateEvent {
    /// Reads one line of the helper's output.
    public init(line: Data) throws {
        self = try JSONDecoder().decode(UpdateEvent.self, from: line)
    }

    /// One line of the helper's output, without the line feed.
    public func line() throws -> Data {
        try JSONEncoder().encode(self)
    }

    fileprivate var isResult: Bool {
        switch self {
        case .upToDate, .available, .relaunching, .failed: true
        case .checking, .downloading, .verifying, .installing: false
        }
    }
}

/// One run of the helper. Its handlers keep it alive until the process has ended, even when nobody listens any more.
private final class UpdaterRun: Sendable {
    private struct State {
        var unread = Data()
        var outputEnded = false
        var ending: String?
        var isInstalling = false
        var hasResult = false
    }

    private let process = Process()
    private let output = Pipe()
    private let events: AsyncStream<UpdateEvent>.Continuation
    private let state = Mutex(State())

    init(_ events: AsyncStream<UpdateEvent>.Continuation) {
        self.events = events
    }

    func start(_ executable: URL, _ arguments: [String]) {
        process.executableURL = executable
        process.arguments = arguments
        process.standardInput = FileHandle.nullDevice
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        process.terminationHandler = { [self] _ in ended() }
        output.fileHandleForReading.readabilityHandler = { [self] in read($0.availableData) }
        do {
            try process.run()
            events.onTermination = { [self] reason in
                if case .cancelled = reason { stop() }
            }
        } catch {
            process.terminationHandler = nil
            output.fileHandleForReading.readabilityHandler = nil
            let error = error as NSError
            events.yield(.failed(.unknown, detail: "The updater did not start: \(error.domain) \(error.code)"))
            events.finish()
        }
    }

    /// Nobody listens any more. A download may be given up, replacing the app may not.
    private func stop() {
        let isInstalling = state.withLock { $0.isInstalling }
        if !isInstalling, process.isRunning { process.terminate() }
    }

    private func read(_ data: Data) {
        guard !data.isEmpty else {
            output.fileHandleForReading.readabilityHandler = nil
            settle(outputEnded: true)
            return
        }
        let lines = state.withLock { state -> [Data] in
            state.unread.append(data)
            guard data.contains(0x0A) else { return [] }
            let parts = state.unread.split(separator: 0x0A, omittingEmptySubsequences: false)
            state.unread = parts.last.map { Data($0) } ?? Data()
            return parts.dropLast().map { Data($0) }
        }
        for line in lines { pass(line) }
    }

    private func pass(_ line: Data) {
        guard let event = try? UpdateEvent(line: line) else {
            Log.updates.error("The updater wrote a line that is not an event")
            return
        }
        state.withLock { state in
            if event == .installing { state.isInstalling = true }
            if event.isResult { state.hasResult = true }
        }
        events.yield(event)
    }

    private func ended() {
        process.terminationHandler = nil
        let kind = process.terminationReason == .uncaughtSignal ? "signal" : "status"
        settle(ending: "The updater ended with \(kind) \(process.terminationStatus)")
    }

    /// The process may end before its last output has arrived, or the other way round.
    private func settle(outputEnded: Bool = false, ending: String? = nil) {
        let (isOver, silentEnding) = state.withLock { state -> (Bool, String?) in
            if outputEnded { state.outputEnded = true }
            if let ending { state.ending = ending }
            guard state.outputEnded, let ending = state.ending else { return (false, nil) }
            return (true, state.hasResult ? nil : ending)
        }
        guard isOver else { return }
        if let silentEnding { events.yield(.failed(.unknown, detail: silentEnding)) }
        events.finish()
    }
}
