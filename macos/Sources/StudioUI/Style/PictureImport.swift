import Foundation
import Observation
import ScreenshotKit

/// Hands a picture from elsewhere to the resident app, which makes it the one behind images, and waits until that is done.
@Observable
final class PictureImport {
    private(set) var isUnderway = false
    /// Set when what the user has given is no image.
    var hasFailed = false

    @ObservationIgnored private let folder: URL?
    @ObservationIgnored private let patience: Duration
    /// Goes up with each picture. Only the last one counts.
    @ObservationIgnored private var count = 0

    /// Checks have a folder of their own.
    init(folder: URL? = nil, patience: Duration = .seconds(60)) {
        self.folder = folder
        self.patience = patience
    }

    /// A file that the user has chosen.
    func take(_ file: URL, for studio: Studio) {
        let number = begin(), folder = place
        Task { hand(on: await Self.copy(file, into: folder), number, to: studio) }
    }

    /// Something that was dropped. Begins at once, because it may be gone a moment later.
    func take(_ provider: NSItemProvider, for studio: Studio) {
        let number = begin()
        HistoryImport.take(provider) { [self] in hand(on: $0, number, to: studio) }
    }

    private var place: URL { folder ?? AppPaths.imports }

    private func begin() -> Int {
        isUnderway = true
        count += 1
        return count
    }

    private func hand(on id: String?, _ number: Int, to studio: Studio) {
        guard number == count else { return }
        guard let id else {
            isUnderway = false
            hasFailed = true
            return
        }
        studio.send(.importBackdrop(id))
        Task {
            await waitForEnd(of: id, in: studio)
            if number == count { isUnderway = false }
        }
    }

    /// The resident app removes the copy as soon as it is done with it, whatever has come of it, and tells the user if that is nothing.
    private func waitForEnd(of id: String, in studio: Studio) async {
        let copy = place.appending(path: id), end = ContinuousClock.now + patience
        while FileManager.default.fileExists(atPath: copy.path), ContinuousClock.now < end { try? await Task.sleep(for: .milliseconds(100)) }
        // The preferences may arrive a little later.
        for _ in 0..<10 where studio.preferences[Key.backdropPicture] != id { try? await Task.sleep(for: .milliseconds(50)) }
    }

    @concurrent
    private nonisolated static func copy(_ file: URL, into folder: URL) async -> String? { HistoryImport.copy(file, into: folder) }
}
