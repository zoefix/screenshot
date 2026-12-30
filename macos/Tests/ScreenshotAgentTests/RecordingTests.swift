import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@MainActor @Suite struct RecordTargetTests {
    private func selection(_ rect: CGRect) -> Selection {
        Selection(rect: rect, window: nil, frames: [], displays: [FakeSource.left, FakeSource.right], style: .plain, action: .record)
    }

    @Test func takesTheDisplayWithMostOfTheArea() throws {
        let target = try #require(RecordTarget(selection(CGRect(x: 350, y: 50, width: 200, height: 100))))
        #expect(target.display == FakeSource.right && target.area.minX == FakeSource.right.frame.minX)
        #expect(!target.isWholeDisplay && RecordTarget(selection(CGRect(x: 10, y: 10, width: 5, height: 5))) == nil)
        #expect(try #require(RecordTarget(selection(FakeSource.left.frame))).isWholeDisplay)
    }

    @Test func moviesHaveEvenSidesThatEncodersCanDo() throws {
        let target = try #require(RecordTarget(selection(CGRect(x: 10, y: 10, width: 100.5, height: 51))))
        let size = target.size(for: .h264, reduced: false), reduced = target.size(for: .h264, reduced: true)
        #expect(size == (200, 102) && reduced == (100, 50))
        let large = Display(id: 9, frame: CGRect(x: 0, y: 0, width: 2560, height: 1440), scale: 2)
        let whole = try #require(RecordTarget(Selection(rect: large.frame, window: nil, frames: [], displays: [large], style: .plain, action: .record)))
        #expect(whole.size(for: .h264, reduced: false) == (4096, 2304) && whole.size(for: .hevc, reduced: false) == (5120, 2880))
    }

    @Test func optionsDecideAboutTheJob() throws {
        let store = TemporaryPreferences(), preferences = store.preferences
        let target = try #require(RecordTarget(selection(CGRect(x: 20, y: 30, width: 100, height: 60))))
        preferences[Key.recordMicrophone] = true
        var options = RecordOptions(preferences)
        let job = options.job(for: target, folder: Data(), hidden: [7], shown: [8])
        #expect(job.area == CGRect(x: 20, y: 30, width: 100, height: 60) && job.width == 200 && job.microphone == "" && job.capturesSystemSound)
        #expect(job.hiddenProcesses == [7] && job.shownWindows == [8] && job.framesPerSecond == 60)
        let result = RecordResult(file: "recording.mp4", seconds: 1, bytes: 1, width: 200, height: 120, sounds: [.system, .microphone])
        #expect(options.conversion(of: result)?.format == .h264)
        #expect(options.conversion(of: RecordResult(file: "", seconds: 1, bytes: 1, width: 2, height: 2, sounds: [.system])) == nil)
        preferences[Key.recordFormat] = .gif
        options = RecordOptions(preferences)
        #expect(RecordOptions.allowed(preferences).microphone == nil, "nobody has allowed it")
        preferences[Key.microphonePermission] = .granted
        #expect(RecordOptions.allowed(preferences).microphone == "")
        let silent = options.job(for: target, folder: Data(), hidden: [], shown: [])
        #expect(!silent.capturesSystemSound && silent.microphone == nil && silent.width == 100 && options.conversion(of: result)?.format == .gif)
    }
}

/// Stands in for the encoder service.
private struct FakeConverter: MovieConverting {
    func convert(_ movie: String, in folder: Data, _ job: MovieJob, to name: String) async throws {
        var isStale = false
        let folder = try URL(resolvingBookmarkData: folder, bookmarkDataIsStale: &isStale)
        try Data("converted".utf8).write(to: folder.appending(path: name))
    }
}

@MainActor @Suite struct MovieDeliveryTests {
    private let store = TemporaryPreferences()
    private let folder = FileManager.default.temporaryDirectory.appending(path: "movies-\(UUID().uuidString)", directoryHint: .isDirectory)
    private let pasteboard = NSPasteboard(name: NSPasteboard.Name("movies-\(UUID().uuidString)"))

    private func deliver(_ sounds: [RecordResult.Sound]) async throws -> [URL] {
        store.preferences[Key.saveFolder] = folder.path
        store.preferences[Key.showThumbnail] = false
        let workshop = try MovieWorkshop(near: folder, store.preferences)
        #expect(store.preferences[Key.unfinishedRecording].isEmpty, "there is nothing to be lost yet")
        workshop.remember()
        #expect(store.preferences[Key.unfinishedRecording] == workshop.folder.path)
        try Data("recorded".utf8).write(to: workshop.movie)
        let delivery = MovieDelivery(
            preferences: store.preferences, thumbnails: ThumbnailStack(preferences: store.preferences), converter: FakeConverter(), pasteboard: pasteboard)
        let target = try #require(RecordTarget(Selection(
            rect: CGRect(x: 0, y: 0, width: 100, height: 100), window: nil, frames: [], displays: [FakeSource.left], style: .plain, action: .record)))
        let result = RecordResult(file: "recording.mp4", seconds: 2, bytes: 8, width: 200, height: 200, sounds: sounds)
        try await delivery.deliver(Recorded(result: result, poster: nil), from: workshop, options: RecordOptions(store.preferences), target: target)
        workshop.close()
        #expect(store.preferences[Key.unfinishedRecording].isEmpty && !FileManager.default.fileExists(atPath: workshop.folder.path))
        return try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
    }

    @Test func theMovieIsMovedAndCanBePasted() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let files = try await deliver([.system])
        #expect(files.count == 1 && files[0].pathExtension == "mp4")
        #expect(try String(contentsOf: files[0], encoding: .utf8) == "recorded")
        #expect(pasteboard.string(forType: .fileURL)?.hasSuffix("mp4") == true)
    }

    @Test func twoSoundsAreMixedFirst() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(try String(contentsOf: try await deliver([.system, .microphone])[0], encoding: .utf8) == "converted")
    }

    @Test func whatWasLeftBehindIsFoundAgain() throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        store.preferences[Key.saveFolder] = folder.path
        #expect(MovieWorkshop(leftIn: store.preferences) == nil)
        let lost = try MovieWorkshop(near: folder, store.preferences)
        lost.remember()
        #expect(MovieWorkshop(leftIn: store.preferences) == nil, "there is nothing in it")
        let again = try MovieWorkshop(near: folder, store.preferences)
        again.remember()
        try Data("recorded".utf8).write(to: again.movie)
        let found = try #require(MovieWorkshop(leftIn: store.preferences))
        found.rescue(MovieDelivery(preferences: store.preferences, thumbnails: ThumbnailStack(preferences: store.preferences), converter: FakeConverter(), pasteboard: pasteboard))
        found.close()
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.path).count == 1)
        withExtendedLifetime(lost) {}
    }

    @Test func timesAreReadable() {
        #expect(RecordBar.text(0) == "00:00" && RecordBar.text(75.9) == "01:15" && RecordBar.text(3723) == "1:02:03")
    }
}
