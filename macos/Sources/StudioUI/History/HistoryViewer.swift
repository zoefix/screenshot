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

    private(set) var entry: CaptureEntry?
    private(set) var picture: HistoryPicture?
    private(set) var hasFailed = false
    /// How many pixels there is room for.
    var room = CGSize.zero
    private var version = 0

    @ObservationIgnored private let store: CaptureStore
    @ObservationIgnored private let preferences: PreferenceModel
    /// What the picture shows, which may still be the capture before.
    @ObservationIgnored private var loaded: Request?

    init(store: CaptureStore, preferences: PreferenceModel) {
        self.store = store
        self.preferences = preferences
    }

    var request: Request { Request(id: entry?.id, version: version, room: room) }

    /// Nil ends it. Another version stands for other pixels under the same identifier.
    func show(_ new: CaptureEntry?, version: Int = 0) {
        if new?.id != entry?.id {
            picture = nil
            loaded = nil
            hasFailed = false
        }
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

    /// Whether the user is still waiting for this.
    private func isWanted(_ request: Request) -> Bool {
        !Task.isCancelled && request.id == entry?.id && request.version == version
    }
}
