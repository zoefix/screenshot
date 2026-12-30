import Foundation
import Synchronization

/// Lines that another program writes, as they arrive, for the one who waits for them.
public final class LineInbox: Sendable {
    private struct State {
        var part = Data()
        var lines: [Data] = []
        var isOver = false
        var waiting: CheckedContinuation<Data?, Never>?
    }

    /// Far more than an answer has.
    private static let longestLine = 8 << 20, portion = 1 << 16

    private let state = Mutex(State())
    private let source: any DispatchSourceRead

    public init(_ handle: FileHandle) {
        let place = handle.fileDescriptor
        source = DispatchSource.makeReadSource(fileDescriptor: place, queue: DispatchQueue(label: AppIdentity.bundleID + ".lines", qos: .userInitiated))
        source.setEventHandler { [weak self] in
            let data = Data(capacity: Self.portion) { read(place, $0, $1) }
            if let data { self?.take(data) } else { self?.end() }
        }
        source.setCancelHandler { try? handle.close() }
        source.activate()
    }

    deinit { source.cancel() }

    /// The next line, or nil when nothing more is going to come. It is over as soon as the one who waits is cancelled.
    public func next() async -> Data? {
        await withTaskCancellationHandler {
            await withCheckedContinuation { waiting in
                let isThere = state.withLock { state -> Bool in
                    guard state.lines.isEmpty, !state.isOver else { return true }
                    state.waiting = waiting
                    return false
                }
                if isThere { waiting.resume(returning: state.withLock { $0.lines.isEmpty ? nil : $0.lines.removeFirst() }) }
            }
        } onCancel: {
            end()
        }
    }

    public func end() {
        source.cancel()
        give { $0.isOver = true }
    }

    private func take(_ data: Data) {
        give { state in
            var parts = (state.part + data).split(separator: UInt8(ascii: "\n"), omittingEmptySubsequences: false).map { Data($0) }
            state.part = parts.popLast() ?? Data()
            state.lines += parts.filter { !$0.isEmpty }
            if state.part.count > Self.longestLine { state.isOver = true }
        }
    }

    /// Hands out the next line if there is one now, and somebody who waits for it.
    private func give(after change: (inout State) -> Void) {
        let (waiting, line) = state.withLock { state -> (CheckedContinuation<Data?, Never>?, Data?) in
            change(&state)
            guard let waiting = state.waiting, state.isOver || !state.lines.isEmpty else { return (nil, nil) }
            state.waiting = nil
            return (waiting, state.lines.isEmpty ? nil : state.lines.removeFirst())
        }
        waiting?.resume(returning: line)
    }
}

private extension Data {
    /// Nil at the end, or when something is wrong.
    init?(capacity: Int, _ read: (UnsafeMutableRawPointer, Int) -> Int) {
        self.init(count: capacity)
        let count = withUnsafeMutableBytes { bytes in bytes.baseAddress.map { read($0, bytes.count) } ?? 0 }
        guard count > 0 else { return nil }
        removeLast(capacity - count)
    }
}
