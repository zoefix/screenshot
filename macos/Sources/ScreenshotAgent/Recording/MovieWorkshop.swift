import Export
import Foundation
import ScreenshotKit

/// The folder in which a movie is made. It is on the disk of the user's folder, so the finished movie only has to be
/// renamed, whatever its size.
final class MovieWorkshop {
    let folder: URL
    private let preferences: Preferences

    /// The app remembers it, so that a movie is not lost when the app or the Mac comes to a sudden end.
    init(near target: URL, _ preferences: Preferences) throws {
        try FileManager.default.createDirectory(at: target, withIntermediateDirectories: true)
        folder = try FileManager.default.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: target, create: true)
        self.preferences = preferences
        preferences[Key.unfinishedRecording] = folder.path
    }

    /// The one that was left behind, if there is something in it.
    init?(leftIn preferences: Preferences) {
        let path = preferences[Key.unfinishedRecording]
        guard !path.isEmpty else { return nil }
        folder = URL(filePath: path, directoryHint: .isDirectory)
        self.preferences = preferences
        guard let size = try? FileManager.default.attributesOfItem(atPath: movie.path)[.size] as? Int, size > 0 else {
            close()
            return nil
        }
    }

    /// The name the recorder service gives it.
    var movie: URL { folder.appending(path: "recording.mp4") }

    /// Gives the sandboxed services access to the folder, and to nothing else.
    func bookmark() throws -> Data { try folder.bookmarkData() }

    /// Moves what there is into the user's folder, as it is.
    func rescue(_ delivery: MovieDelivery) {
        guard FileManager.default.fileExists(atPath: movie.path) else { return }
        delivery.rescue(movie)
    }

    func close() {
        try? FileManager.default.removeItem(at: folder)
        if preferences[Key.unfinishedRecording] == folder.path { preferences[Key.unfinishedRecording] = "" }
    }
}
