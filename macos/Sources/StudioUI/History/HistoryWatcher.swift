import CoreServices
import Foundation

nonisolated enum HistoryChange: Equatable, Sendable {
    /// These were added, changed or removed.
    case captures(Set<String>)
    /// So much has happened that the system has lost track of it.
    case everything
}

/// Tells for as long as it lives which captures change, whoever changes them: the app, the editor or a cleaning.
final class HistoryWatcher {
    let changes: AsyncStream<HistoryChange>
    private nonisolated let report: AsyncStream<HistoryChange>.Continuation
    private var stream: FSEventStreamRef?

    init(_ folder: URL) {
        (changes, report) = AsyncStream.makeStream(of: HistoryChange.self)
        var context = FSEventStreamContext(
            version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil,
            copyDescription: nil)
        let listen: FSEventStreamCallback = { _, info, count, paths, flags, _ in
            guard let info else { return }
            let watcher = Unmanaged<HistoryWatcher>.fromOpaque(info).takeUnretainedValue()
            let changed = Unmanaged<NSArray>.fromOpaque(paths).takeUnretainedValue() as? [String] ?? []
            let flags = Array(UnsafeBufferPointer(start: flags, count: count))
            watcher.report.yield(HistoryChange(paths: changed, flags: flags))
        }
        let options = kFSEventStreamCreateFlagUseCFTypes | kFSEventStreamCreateFlagFileEvents
            | kFSEventStreamCreateFlagNoDefer
        // Nothing would be reported for a path with links in it.
        let place = try? folder.resourceValues(forKeys: [.canonicalPathKey]).canonicalPath
        stream = FSEventStreamCreate(
            nil, listen, &context, [place ?? folder.path(percentEncoded: false)] as CFArray,
            FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.2, FSEventStreamCreateFlags(options))
        guard let stream else { return }
        // The callback arrives on the same thread that ends the stream, so never after its end.
        FSEventStreamSetDispatchQueue(stream, .main)
        FSEventStreamStart(stream)
    }

    isolated deinit {
        report.finish()
        guard let stream else { return }
        FSEventStreamStop(stream)
        FSEventStreamInvalidate(stream)
        FSEventStreamRelease(stream)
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
