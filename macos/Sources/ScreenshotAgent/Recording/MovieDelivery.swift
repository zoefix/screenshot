import AppKit
import Export
import ScreenshotKit

/// Brings a finished recording into the user's folder, to the clipboard and into the corner of the screen.
final class MovieDelivery {
    private let preferences: Preferences
    private let thumbnails: ThumbnailStack
    private let converter: any MovieConverting
    private let pasteboard: NSPasteboard

    init(preferences: Preferences, thumbnails: ThumbnailStack, converter: any MovieConverting = MovieConverter(), pasteboard: NSPasteboard = .general) {
        self.preferences = preferences
        self.thumbnails = thumbnails
        self.converter = converter
        self.pasteboard = pasteboard
    }

    func deliver(_ recorded: Recorded, from workshop: MovieWorkshop, options: RecordOptions, target: RecordTarget) async throws {
        let result = recorded.result
        var movie = workshop.folder.appending(path: result.file)
        if let job = options.conversion(of: result) {
            let name = "finished." + job.format.fileExtension
            try await converter.convert(result.file, in: try workshop.bookmark(), job, to: name)
            movie = workshop.folder.appending(path: name)
        }
        let context = FileSaver.Context(date: Date(), appName: target.appName, width: result.width, height: result.height, kind: .recording)
        let file = try FileSaver(preferences).take(movie, context: context)
        if preferences[Key.copyRecording] {
            pasteboard.clearContents()
            pasteboard.writeObjects([file as NSURL])
        }
        guard preferences[Key.showThumbnail], let poster = recorded.poster else { return Toast.show(L("record.saved"), symbol: "checkmark.circle") }
        thumbnails.add(Thumbnail(
            image: poster, size: target.area.size, file: file, savedFile: file, context: context,
            settings: ExportSettings(preferences, style: .plain), origin: target.area, movieSeconds: result.seconds))
    }

    /// For a movie whose recording did not end well.
    func rescue(_ movie: URL) {
        let context = FileSaver.Context(date: Date(), appName: nil, width: 0, height: 0, kind: .recording)
        do {
            _ = try FileSaver(preferences).take(movie, context: context)
            Toast.show(L("record.rescued"), symbol: "lifepreserver", seconds: 6)
        } catch {
            Log.output.error("Recording was not rescued: \(String(describing: error), privacy: .public)")
        }
    }
}

/// Makes another movie or an animation of a movie. The app uses the encoder service, checks their own process.
nonisolated protocol MovieConverting: Sendable {
    /// Both names are those of files in the folder of the bookmark.
    func convert(_ movie: String, in folder: Data, _ job: MovieJob, to name: String) async throws
}

nonisolated struct MovieConverter: MovieConverting {
    func convert(_ movie: String, in folder: Data, _ job: MovieJob, to name: String) async throws {
        let description = try JSONEncoder().encode(MovieExport(folder: folder, source: movie, target: name, job: job))
        let connection = ServiceConnection<any EncoderProtocol>(AppIdentity.encoderBundleID, (any EncoderProtocol).self)
        defer { connection.close() }
        try await connection.call { (service, answer: SingleAnswer<Void>) in
            service.export(description) { reason in
                if let reason { answer.fail(.encoder(reason)) } else { answer.succeed(()) }
            }
        }
    }
}
