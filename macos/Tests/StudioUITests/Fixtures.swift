import Foundation
import ScreenshotKit
import Synchronization
@testable import StudioUI

/// Preferences that vanish with the test.
final class TemporaryPreferences {
    let suite = "screenshot-studio-tests-" + UUID().uuidString
    let store: Preferences
    let model: PreferenceModel

    init() {
        store = Preferences(suite: suite)
        model = PreferenceModel(store: store)
    }

    isolated deinit { UserDefaults.standard.removePersistentDomain(forName: suite) }
}

/// Keeps what would have been asked of the resident app.
final class Outbox {
    private(set) var commands: [AgentCommand] = []

    func send(_ command: AgentCommand) { commands.append(command) }

    func empty() -> [AgentCommand] {
        defer { commands = [] }
        return commands
    }
}

/// Reports what a test wrote down, and stays at work afterwards when asked to.
nonisolated final class ScriptedUpdates: UpdateService {
    private let checks: [UpdateEvent]
    private let installation: [UpdateEvent]
    private let staysAtWork: Bool
    private let interruptions = Mutex(0)

    /// How often somebody stopped listening before the end.
    var interruptionCount: Int { interruptions.withLock { $0 } }

    init(checks: [UpdateEvent] = [], installation: [UpdateEvent] = [], staysAtWork: Bool = false) {
        self.checks = checks
        self.installation = installation
        self.staysAtWork = staysAtWork
    }

    func check() -> AsyncStream<UpdateEvent> { stream(checks) }
    func install(_ release: ReleaseInfo) -> AsyncStream<UpdateEvent> { stream(installation) }

    private func stream(_ events: [UpdateEvent]) -> AsyncStream<UpdateEvent> {
        AsyncStream { continuation in
            continuation.onTermination = { [self] reason in
                if case .cancelled = reason { interruptions.withLock { $0 += 1 } }
            }
            for event in events { continuation.yield(event) }
            if !staysAtWork { continuation.finish() }
        }
    }
}

nonisolated extension ReleaseInfo {
    static func sample(
        _ version: String, page: String = "https://github.com/zoefix/screenshot/releases/tag/v2.0.0"
    ) -> ReleaseInfo {
        let files = "https://github.com/zoefix/screenshot/releases/download/v2.0.0/"
        return ReleaseInfo(
            version: version, title: version, notes: "- Faster", page: URL(string: page)!,
            publishedAt: Date(timeIntervalSince1970: 1_800_000_000),
            archive: URL(string: files + "Screenshot-macOS.zip")!, archiveSize: 1_000,
            checksums: URL(string: files + "SHA256SUMS.txt")!)
    }
}

/// The texts of the app, read from the repository.
nonisolated enum Texts {
    static let repository = URL(filePath: #filePath).appending(path: "../../../..").standardizedFileURL

    static func load(_ name: String) throws -> [String: [String: String]] {
        let file = repository.appending(path: "spec/strings/\(name).json")
        return try JSONDecoder().decode([String: [String: String]].self, from: Data(contentsOf: file))
    }

    /// All texts of the app: Studio and the resident app share some.
    static func load() throws -> [String: [String: String]] {
        let folder = repository.appending(path: "spec/strings")
        let names = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil).filter { $0.pathExtension == "json" }
        return try names.map { try load($0.deletingPathExtension().lastPathComponent) }.reduce(into: [:]) { $0.merge($1) { first, _ in first } }
    }
}

/// Lets work on the main actor go on until the condition holds. False when that takes far too long.
func eventually(_ condition: () -> Bool) async -> Bool {
    let start = ContinuousClock.now
    // Long, because the system reports changes of files late while somebody else writes many thousands of them.
    while ContinuousClock.now - start < .seconds(40) {
        if condition() { return true }
        try? await Task.sleep(for: .milliseconds(10))
    }
    return condition()
}
