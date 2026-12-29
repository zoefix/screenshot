import Foundation
import os
import ScreenshotKit

/// `screenshot-updater`: finds, downloads and installs updates and exits as soon as that is done. What it has to say
/// goes to the output as `UpdateEvent`s.
public enum UpdaterCommand {
    private static let usage = """
        usage: screenshot-updater check
               screenshot-updater install --release <release as JSON>

        """
    private static let interruptions = [SIGTERM, SIGINT, SIGHUP]

    /// Takes the arguments without the program's own name and returns the exit status.
    public static func run(_ arguments: [String]) async -> Int32 {
        // An update quits the app that reads the output. Writing to nobody must not end this process.
        signal(SIGPIPE, SIG_IGN)
        // Before the app is being replaced a signal cancels the work, which then cleans up. After that nothing may.
        for number in interruptions { signal(number, SIG_IGN) }

        let report = EventPrinter(), options = Array(arguments.dropFirst())
        switch arguments.first {
        case "check" where options.isEmpty:
            return await interruptible { await perform(report) { try await check(report) } }
        case "install":
            guard let found = values(of: ["--release"], in: options) else { break }
            return await interruptible { await perform(report) { try await install(found[0], report) } }
        case Replacement.command:
            guard let found = values(of: ["--app", "--version"], in: options) else { break }
            return await perform(report) { try await replace(found[0], with: found[1], report) }
        default: break
        }
        try? FileHandle.standardError.write(contentsOf: Data(usage.utf8))
        return EX_USAGE
    }

    private static func check(_ report: EventPrinter) async throws {
        report(.checking)
        let http = HTTPClient(source: try UpdateSource(), version: AppIdentity.version)
        let release = try await ReleaseCheck(http: http).newerRelease()
        report(release.map(UpdateEvent.available) ?? .upToDate)
    }

    private static func install(_ description: String, _ report: EventPrinter) async throws {
        guard let release = try? JSONDecoder().decode(ReleaseInfo.self, from: Data(description.utf8)) else {
            throw UpdateError(.unknown, "The release on the command line is unreadable")
        }
        let http = HTTPClient(source: try UpdateSource(), version: AppIdentity.version)
        try await Installer(app: AppIdentity.appBundle.bundleURL, http: http, report: report).install(release)
    }

    private static func replace(_ app: String, with version: String, _ report: EventPrinter) async throws {
        let replacement = Replacement(
            app: URL(filePath: app, directoryHint: .isDirectory),
            workspace: try .holding(Bundle.main.executableURL),
            version: version, source: try UpdateSource(), report: report)
        try await replacement.run()
    }

    // MARK: Running

    private static func perform(_ report: EventPrinter, _ work: () async throws -> Void) async -> Int32 {
        do {
            try await work()
            return EXIT_SUCCESS
        } catch {
            // Whoever interrupted the work does not wait for an explanation.
            if Task.isCancelled { return EXIT_FAILURE }
            let error = error as? UpdateError ?? UpdateError(.unknown, "Unexpected", error)
            Log.updates.error("\(error.failure.rawValue, privacy: .public): \(error.detail, privacy: .public)")
            report(.failed(error.failure, detail: error.detail))
            return EXIT_FAILURE
        }
    }

    private static func interruptible(_ work: @escaping @Sendable () async -> Int32) async -> Int32 {
        let task = Task { await work() }
        let sources = interruptions.map { number -> any DispatchSourceSignal in
            let source = DispatchSource.makeSignalSource(signal: number, queue: .global())
            source.setEventHandler { task.cancel() }
            source.activate()
            return source
        }
        defer { sources.forEach { $0.cancel() } }
        return await task.value
    }

    /// The values of `--name value` pairs in the order of `names`. All of them have to be there, and nothing else.
    private static func values(of names: [String], in words: [String]) -> [String]? {
        let pairs = stride(from: 0, to: words.count - 1, by: 2).map { (words[$0], words[$0 + 1]) }
        let options = Dictionary(pairs, uniquingKeysWith: { first, _ in first })
        guard words.count == names.count * 2, Set(options.keys) == Set(names) else { return nil }
        return names.compactMap { options[$0] }
    }
}
