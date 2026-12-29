import Foundation
import ScreenshotKit

/// What the history holds and takes up on the disk.
nonisolated struct HistoryUsage: Equatable, Sendable {
    /// Without those that nobody wants to keep.
    let count: Int
    let bytes: Int

    @concurrent
    static func measure(_ store: CaptureStore) async -> HistoryUsage {
        HistoryUsage(count: store.entries().filter { !$0.isTemporary }.count, bytes: store.size)
    }

    @concurrent
    static func identifiers(in store: CaptureStore) async -> [String] { store.entries().map(\.id) }

    /// False when something was left.
    @concurrent
    static func deleteAll(in store: CaptureStore) async -> Bool {
        do {
            try store.removeAll()
            return true
        } catch {
            Log.studio.error("History was not deleted: \(String(describing: error), privacy: .public)")
            return false
        }
    }
}
