import Foundation
import ScreenshotKit
import Synchronization

/// One run of the program that asks an assistant, seen from the outside: it takes questions and gives answers, and ends as soon as
/// nobody holds these two any more. What is asked is none of the resident app's business, so the reader gets both.
nonisolated final class AssistantProcess: Sendable {
    let questions: FileHandle
    let answers: FileHandle

    init(_ choice: AssistantChoice, program: URL = AppPaths.assistants) throws {
        let input = Pipe(), output = Pipe(), process = Process()
        process.executableURL = program
        process.arguments = choice.arguments
        process.standardInput = input
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        process.qualityOfService = .userInitiated
        try process.run()
        questions = input.fileHandleForWriting
        answers = output.fileHandleForReading
    }

    deinit { close() }

    /// The reader has ends of its own.
    func close() {
        try? questions.close()
        try? answers.close()
    }
}

/// Gets an assistant ready a little early. That takes about as long as somebody needs to select an area.
nonisolated final class AssistantRoom: Sendable {
    static let shared = AssistantRoom()

    private struct Guest: Sendable {
        let choice: AssistantChoice
        let process: AssistantProcess
        let number: Int
    }

    /// In seconds. After that nobody is going to need it.
    private let patience: Double
    private let start: @Sendable (AssistantChoice) throws -> AssistantProcess
    private let state = Mutex<(guest: Guest?, count: Int)>((nil, 0))
    /// One thing after the other, so one that is just being started counts as well.
    private let queue = DispatchQueue(label: "assistant-room", qos: .userInitiated)

    init(patience: Double = 45, start: @escaping @Sendable (AssistantChoice) throws -> AssistantProcess = { try AssistantProcess($0) }) {
        self.patience = patience
        self.start = start
    }

    /// Somebody is probably about to need this one.
    func prepare(_ choice: AssistantChoice) {
        // Nobody has to wait for the start of a process.
        queue.async { [self] in
            guard state.withLock({ $0.guest?.choice }) != choice, let process = try? start(choice) else { return }
            let number = state.withLock { state in
                state.count += 1
                state.guest = Guest(choice: choice, process: process, number: state.count)
                return state.count
            }
            DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + patience) { [weak self] in
                self?.state.withLock { if $0.guest?.number == number { $0.guest = nil } }
            }
        }
    }

    /// The one that is waiting if it is the right one, or else a new one.
    func take(_ choice: AssistantChoice) throws -> AssistantProcess {
        let guest = queue.sync {
            state.withLock { state in
                defer { state.guest = nil }
                return state.guest
            }
        }
        if let guest, guest.choice == choice { return guest.process }
        return try start(choice)
    }

    /// Nobody needs one after all.
    func clear() { queue.async { [self] in state.withLock { $0.guest = nil } } }
}
