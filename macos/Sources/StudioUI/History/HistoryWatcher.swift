import CoreServices
import Foundation

nonisolated enum HistoryChange: Equatable, Sendable {
    /// These were added, changed or removed.
    case captures(Set<String>)
    /// So much has happened that the system has lost track of it.
    case everything
}

/// Tells for as long as it lives which captures change, whoever changes them: the app, the editor or a cleaning.
nonisolated final class HistoryWatcher {
    let changes: AsyncStream<HistoryChange>
    private let report: Report
    private let stream: FSEventStreamRef?

    init(_ folder: URL) {
        let (changes, continuation) = AsyncStream.makeStream(of: HistoryChange.self)
        self.changes = changes
        report = Report(continuation)
        var context = FSEventStreamContext(
            version: 0, info: Unmanaged.passUnretained(report).toOpaque(),
            retain: { info in
                guard let info else { return nil }
                return UnsafeRawPointer(Unmanaged<Report>.fromOpaque(info).retain().toOpaque())
            },
            release: { info in
                guard let info else { return }
                Unmanaged<Report>.fromOpaque(info).release()
            },
            copyDescription: nil)
        let listen: FSEventStreamCallback = { _, info, count, paths, flags, _ in
            guard let info else { return }
            let changed = Unmanaged<NSArray>.fromOpaque(paths).takeUnretainedValue() as? [String] ?? []
            let flags = Array(UnsafeBufferPointer(start: flags, count: count))
            let report = Unmanaged<Report>.fromOpaque(info).takeUnretainedValue()
            report.changes.yield(HistoryChange(paths: changed, flags: flags))
        }
        let options = kFSEventStreamCreateFlagUseCFTypes | kFSEventStreamCreateFlagFileEvents
            | kFSEventStreamCreateFlagNoDefer
        // Nothing would be reported for a path with links in it.
        let place = try? folder.resourceValues(forKeys: [.canonicalPathKey]).canonicalPath
        stream = FSEventStreamCreate(
            nil, listen, &context, [place ?? folder.path(percentEncoded: false)] as CFArray,
            FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.2, FSEventStreamCreateFlags(options))
        guard let stream else { return }
        FSEventStreamSetDispatchQueue(stream, .main)
        FSEventStreamStart(stream)
    }

    deinit {
        report.changes.finish()
        guard let stream else { return }
        FSEventStreamStop(stream)
        FSEventStreamInvalidate(stream)
        FSEventStreamRelease(stream)
    }

    /// The stream keeps it, because it may still be about to report something while it is stopped.
    private nonisolated final class Report: Sendable {
        let changes: AsyncStream<HistoryChange>.Continuation

        init(_ changes: AsyncStream<HistoryChange>.Continuation) { self.changes = changes }
    }
}

nonisolated extension HistoryChange {
    /// What the system says when it could not keep up.
    private static let gaps = kFSEventStreamEventFlagMustScanSubDirs | kFSEventStreamEventFlagUserDropped
        | kFSEventStreamEventFlagKernelDropped

    init(paths: [String], flags: [FSEventStreamEventFlags]) {
        if flags.contains(where: { Int($0) & Self.gaps != 0 }) {
            self = .everything
        } else {
            self = .captures(Set(paths.compactMap(Self.capture)))
        }
    }

    /// The identifier in the path of a capture or of one of its files. While a capture is written, its folder has
    /// another name, so nothing is reported until it is complete.
    private static func capture(_ path: String) -> String? {
        path.split(separator: "/").last { UUID(uuidString: String($0)) != nil }.map(String.init)
    }
}
