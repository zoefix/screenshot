import Export
import Foundation
import Observation
import ScreenshotKit

/// The capture that is shown large, in a picture that is as sharp as the window needs it.
@Observable
final class HistoryViewer {
    /// Everything the picture depends on. When one of them changes, it is made again.
    nonisolated struct Request: Equatable, Sendable {
        let id: String?
        let version: Int
        let room: CGSize
    }

    /// The text is about the picture, however large it is.
    nonisolated struct TextRequest: Equatable, Sendable {
        let id: String?
        let version: Int
        let isReady: Bool
    }

    private(set) var entry: CaptureEntry?
    private(set) var picture: HistoryPicture?
    let text: PictureReader
    private(set) var hasFailed = false
    /// How many pixels there is room for.
    var room = CGSize.zero
    private var version = 0

    @ObservationIgnored private let store: CaptureStore
    @ObservationIgnored private let preferences: PreferenceModel
    /// What the picture shows, which may still be the capture before.
    @ObservationIgnored private var loaded: Request?

    init(store: CaptureStore, preferences: PreferenceModel, reader: any TextReading) {
        self.store = store
        self.preferences = preferences
        text = PictureReader(reader)
    }

    var request: Request { Request(id: entry?.id, version: version, room: room) }
    var textRequest: TextRequest { TextRequest(id: entry?.id, version: version, isReady: picture != nil) }

    /// Nil ends it. Another version stands for other pixels under the same identifier.
    func show(_ new: CaptureEntry?, version: Int = 0) {
        if new?.id != entry?.id {
            picture = nil
            loaded = nil
            hasFailed = false
        }
        if new?.id != entry?.id || version != self.version { text.reset() }
        entry = new
        self.version = version
    }

    /// Makes the picture for the current request, at first out of what is there already.
    func load() async {
        let wanted = request
        guard let entry, wanted != loaded, room.width > 0, room.height > 0 else { return }
        let settings = ExportSettings(preferences.store, style: entry.style)
        if let loaded, loaded.version == wanted.version {
            // The window or the zoom is changing, and that takes a moment.
            guard (try? await Task.sleep(for: .milliseconds(250))) != nil else { return }
        } else if picture == nil {
            let preview = await HistoryPicture.preview(of: entry, in: store, settings)
            guard isWanted(wanted) else { return }
            picture = preview
        }
        do {
            let new = try await HistoryPicture.load(entry, in: store, settings, room: wanted.room)
            guard isWanted(wanted) else { return }
            picture = new
            loaded = wanted
            hasFailed = false
        } catch {
            guard isWanted(wanted) else { return }
            Log.studio.error("Capture was not shown: \(String(describing: error), privacy: .public)")
            hasFailed = picture == nil
        }
    }

    // MARK: Text

    /// Whoever looks at a picture for more than a moment can select its text. For a long one that would take seconds, so
    /// it waits until somebody asks for it.
    func prepareText() async {
        guard picture != nil, let entry, entry.kind != .long,
              (try? await Task.sleep(for: .milliseconds(500))) != nil else { return }
        _ = await readText()
    }

    /// Only what can be seen: what is covered or cropped away has no text.
    func readText() async -> PictureReader.Outcome {
        guard let entry else { return .failed }
        return await text.read { [store] in try StoredCapture(entry, in: store).finished() }
    }

    /// Whether the user is still waiting for this.
    private func isWanted(_ request: Request) -> Bool {
        !Task.isCancelled && request.id == entry?.id && request.version == version
    }
}
