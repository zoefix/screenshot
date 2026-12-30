import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import ScreenshotAgent

@Suite(.timeLimit(.minutes(1))) struct AssistantProcessTests {
    /// Stands for the program: says what it was started with, and then every line that it hears.
    private static func program() throws -> URL {
        let file = FileManager.default.temporaryDirectory.appending(path: "assistant-\(UUID().uuidString)")
        try Data("#!/bin/sh\necho \"$@\"\nexec cat\n".utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: file.path)
        return file
    }

    /// How often one was started, and those that are still there.
    private nonisolated final class Starts: Sendable {
        let choices = Mutex<[AssistantChoice]>([])
        let program: URL

        init(_ program: URL) { self.program = program }

        func start(_ choice: AssistantChoice) throws -> AssistantProcess {
            choices.withLock { $0.append(choice) }
            return try AssistantProcess(choice, program: program)
        }

        var count: Int { choices.withLock { $0.count } }
    }

    private func eventually(_ isTrue: () -> Bool) async -> Bool {
        for _ in 0..<400 {
            if isTrue() { return true }
            try? await Task.sleep(for: .milliseconds(5))
        }
        return isTrue()
    }

    @Test func itAnswersUntilNobodyHoldsIt() async throws {
        let program = try Self.program()
        defer { try? FileManager.default.removeItem(at: program) }
        let process = try AssistantProcess(AssistantChoice(.codex, model: "gpt-6-luna", effort: "low"), program: program)
        let inbox = LineInbox(process.answers)
        #expect(await inbox.next() == Data("translate codex gpt-6-luna low".utf8))
        try process.questions.write(contentsOf: Data("{}\n".utf8))
        #expect(await inbox.next() == Data("{}".utf8))
        try process.questions.close()
        #expect(await inbox.next() == nil)
    }

    @Test func withoutTheProgramThereIsNone() {
        #expect(throws: (any Error).self) { try AssistantProcess(AssistantChoice(.agy), program: URL(filePath: "/nowhere/assistants")) }
    }

    @Test func oneThatWaitsIsUsedOnce() async throws {
        let program = try Self.program(), starts = Starts(program), room = AssistantRoom { try starts.start($0) }
        defer { try? FileManager.default.removeItem(at: program) }
        let choice = AssistantChoice(.qwen)
        room.prepare(choice)
        #expect(await eventually { starts.count == 1 })
        // Somebody presses the shortcut twice.
        room.prepare(choice)
        try await Task.sleep(for: .milliseconds(60))
        _ = try room.take(choice)
        #expect(starts.count == 1)
        _ = try room.take(choice)
        #expect(starts.count == 2)
    }

    @Test func anotherOneDoesNotHelp() async throws {
        let program = try Self.program(), starts = Starts(program), room = AssistantRoom { try starts.start($0) }
        defer { try? FileManager.default.removeItem(at: program) }
        room.prepare(AssistantChoice(.qwen))
        #expect(await eventually { starts.count == 1 })
        _ = try room.take(AssistantChoice(.qwen, model: "qwen4-max"))
        #expect(starts.choices.withLock { $0.map(\.model) } == ["", "qwen4-max"])
    }

    @Test func nobodyWaitsForever() async throws {
        let program = try Self.program(), starts = Starts(program), room = AssistantRoom(patience: 0.05) { try starts.start($0) }
        defer { try? FileManager.default.removeItem(at: program) }
        let choice = AssistantChoice(.dsh)
        room.prepare(choice)
        #expect(await eventually { starts.count == 1 })
        try await Task.sleep(for: .milliseconds(200))
        _ = try room.take(choice)
        #expect(starts.count == 2, "the first one is gone")
        room.prepare(choice)
        #expect(await eventually { starts.count == 3 })
        room.clear()
        _ = try room.take(choice)
        #expect(starts.count == 4)
    }
}
