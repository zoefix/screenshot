import Export
import Foundation
import ScreenshotKit

/// The folder in which a movie is made. It is on the disk of the user's folder, so the finished movie only has to be
/// renamed, whatever its size.
final class MovieWorkshop {
    let folder: URL
    private let preferences: Preferences
    private var access: Data?

    init(near target: URL, _ preferences: Preferences) throws {
        try FileManager.default.createDirectory(at: target, withIntermediateDirectories: true)
        folder = try FileManager.default.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: target, create: true)
        self.preferences = preferences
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

    /// From now on there is something in it that must not be lost, even if the app or the Mac comes to a sudden end.
    func remember() { preferences[Key.unfinishedRecording] = folder.path }

    /// Gives the sandboxed services access to the folder, and to nothing else. Always the same, so that jobs can be compared.
    func bookmark() throws -> Data {
        if let access { return access }
        let new = try folder.bookmarkData()
        access = new
        return new
    }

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
