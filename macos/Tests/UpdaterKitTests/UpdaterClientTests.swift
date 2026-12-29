import Foundation
import ScreenshotKit
import Testing
@testable import UpdaterKit

/// The client only knows what its helper prints, so shell scripts stand in for it.
@Suite(.timeLimit(.minutes(1))) struct UpdaterClientTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    private func makeClient(_ script: String...) throws -> UpdaterClient {
        let text = "#!/bin/sh\n" + script.joined(separator: "\n") + "\n"
        return UpdaterClient(executable: try folder.write(Data(text.utf8), to: "helper", permissions: 0o755))
    }

    /// Shell commands that print `events` the way the helper does.
    private func printing(_ events: UpdateEvent...) throws -> String {
        let commands = try events.map { event in
            "cat <<'EVENT'\n" + String(decoding: try event.line(), as: UTF8.self) + "\nEVENT"
        }
        return commands.joined(separator: "\n")
    }

    /// A shell command that leaves the number of the helper's process in a file.
    private let writingItsNumber = "echo $$ > \"$(dirname \"$0\")/process\""

    private func helperProcess() async throws -> pid_t {
        let file = folder.url.appending(path: "process")
        while true {
            let text = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
            if text.hasSuffix("\n"), let number = pid_t(text.dropLast()) { return number }
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func isAlive(_ process: pid_t) -> Bool { kill(process, 0) == 0 }

    private func collect(_ stream: AsyncStream<UpdateEvent>) async -> [UpdateEvent] {
        var events: [UpdateEvent] = []
        for await event in stream { events.append(event) }
        return events
    }

    private func isUnknownFailure(_ event: UpdateEvent?) -> Bool {
        if case .failed(.unknown, _) = event { true } else { false }
    }

    @Test func everyEventSurvivesBeingPrinted() throws {
        let events: [UpdateEvent] = [
            .checking, .upToDate, .available(release()), .downloading(fraction: 0.5), .verifying, .installing,
            .relaunching, .failed(.checksum, detail: "Line one\nline two"),
        ]
        for event in events {
            let line = try event.line()
            #expect(!line.contains(0x0A))
            let copy = try UpdateEvent(line: line)
            #expect(copy == event)
        }
    }

    @Test func passesEventsOnInOrder() async throws {
        let client = try makeClient(try printing(.checking, .available(release())))
        let events = await collect(client.check())
        #expect(events == [.checking, .available(release())])
    }

    @Test func namesTheReleaseWithoutItsNotes() async throws {
        let client = try makeClient(#"printf '%s\n' "$@" > "$(dirname "$0")/arguments""#)
        _ = await collect(client.install(release()))
        let text = try String(contentsOf: folder.url.appending(path: "arguments"), encoding: .utf8)
        let arguments = text.split(separator: "\n").map { String($0) }
        #expect(arguments.count == 3 && arguments.starts(with: ["install", "--release"]))
        let sent = try JSONDecoder().decode(ReleaseInfo.self, from: Data((arguments.last ?? "").utf8))
        var expected = release()
        expected.notes = ""
        #expect(sent == expected)
    }

    @Test func reportsAMissingHelper() async {
        let client = UpdaterClient(executable: folder.url.appending(path: "missing"))
        let events = await collect(client.check())
        #expect(events.count == 1 && isUnknownFailure(events.first))
    }

    @Test(arguments: ["exit 3", "kill -KILL $$", "echo nonsense", "true"])
    func reportsAHelperThatEndsWithoutAResult(ending: String) async throws {
        let client = try makeClient(try printing(.checking), ending)
        let events = await collect(client.check())
        #expect(events.count == 2 && events.first == .checking && isUnknownFailure(events.last))
    }

    @Test func addsNothingToAResult() async throws {
        let failure = UpdateEvent.failed(.offline, detail: "No network")
        let client = try makeClient(try printing(failure), "exit 1")
        let events = await collect(client.check())
        #expect(events == [failure])
    }

    @Test func stopsTheHelperWhenNobodyListens() async throws {
        let client = try makeClient(writingItsNumber, try printing(.checking), "exec sleep 60")
        for await _ in client.check() { break }
        let process = try await helperProcess()
        while isAlive(process) { try await Task.sleep(for: .milliseconds(10)) }
    }

    @Test func leavesTheHelperAloneWhileItReplacesTheApp() async throws {
        let client = try makeClient(writingItsNumber, try printing(.installing), "exec sleep 60")
        for await _ in client.install(release()) { break }
        let process = try await helperProcess()
        try await Task.sleep(for: .milliseconds(300))
        #expect(isAlive(process))
        kill(process, SIGKILL)
    }
}
