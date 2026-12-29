import CoreGraphics
import Foundation
import ScreenshotKit

/// Finds out what is written in captures, so that they can be found by it. One after the other and never while the
/// battery is low, because nobody is waiting for it.
final class HistoryReader {
    /// More would need several hundred megabytes in one of the services.
    private nonisolated static let mostPixels = 100_000_000

    private let store: CaptureStore
    private let reader: any TextReading
    private let decode: @Sendable (Data) async throws -> Bitmap
    private let hasPower: @Sendable () -> Bool
    private var last: Task<Void, Never>?

    /// The encoder service decodes the images, as the system's decoders leave something behind in a process.
    init(
        store: CaptureStore, reader: any TextReading,
        decode: @escaping @Sendable (Data) async throws -> Bitmap = { try await ImageDecoder.decode($0).0 },
        hasPower: @escaping @Sendable () -> Bool = { PowerSupply.isAmple }
    ) {
        self.store = store
        self.reader = reader
        self.decode = decode
        self.hasPower = hasPower
    }

    /// The text is in the history a while later.
    func read(_ id: String) {
        let previous = last, store = store, reader = reader, decode = decode, hasPower = hasPower
        last = Task.detached(priority: .utility) {
            await previous?.value
            guard hasPower(), let entry = store.entry(id), entry.width * entry.height <= HistoryReader.mostPixels
            else { return }
            do {
                let picture = try await decode(Data(contentsOf: store.image(of: id), options: .mappedIfSafe))
                let area = CGRect(x: 0, y: 0, width: picture.width, height: picture.height)
                let job = ReadJob(region: area, scale: entry.scale, findsCodes: false)
                let text = try await reader.read(picture, job: job).blocks.map(\.text).joined(separator: "\n")
                if !text.isEmpty { try store.addText(text, to: id) }
            } catch {
                Log.app.error("Capture was not read: \(String(describing: error), privacy: .public)")
            }
        }
    }
}
