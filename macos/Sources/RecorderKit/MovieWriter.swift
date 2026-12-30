import AVFoundation
import MovieKit
import ScreenshotKit

/// Writes pictures and sounds into a movie while they arrive. What is older than a second stays playable even if the
/// process or the Mac comes to a sudden end. Only one thread may use it at a time.
final class MovieWriter {
    typealias Sound = RecordResult.Sound

    /// A sound that stays behind the pictures by more than this has probably come to its end, such as that of a microphone that was unplugged.
    private static let patience = CMTime(value: 3, timescale: 1)

    let file: URL
    let sounds: [Sound]

    private let writer: AVAssetWriter
    private let video: AVAssetWriterInput
    private let pictures: AVAssetWriterInputPixelBufferAdaptor
    private let tracks: [Sound: SoundTrack]
    private var lastPicture = CMTime.negativeInfinity

    init(file: URL, format: VideoFormat, sounds: [Sound]) throws {
        self.file = file
        self.sounds = sounds
        writer = try AVAssetWriter(outputURL: file, fileType: file.pathExtension == "mov" ? .mov : .mp4)
        writer.movieFragmentInterval = CMTime(value: 1, timescale: 1)
        // To put its description first, the writer would keep everything in a file of its own until the end, and nothing
        // would be left if there is none. What comes after the recording does that.
        writer.shouldOptimizeForNetworkUse = false
        video = AVAssetWriterInput(mediaType: .video, outputSettings: format.settings)
        video.expectsMediaDataInRealTime = true
        pictures = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: video, sourcePixelBufferAttributes: nil)
        writer.add(video)
        tracks = Dictionary(uniqueKeysWithValues: sounds.map { sound in
            let input = AVAssetWriterInput(mediaType: .audio, outputSettings: VideoFormat.sound)
            input.expectsMediaDataInRealTime = true
            return (sound, SoundTrack(input))
        })
        for sound in sounds { writer.add(tracks[sound]!.input) }
        guard writer.startWriting() else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        writer.startSession(atSourceTime: .zero)
    }

    /// What went wrong, if anything did.
    var error: (any Error)? { writer.status == .failed ? writer.error ?? CocoaError(.fileWriteUnknown) : nil }

    /// `time` is that of the movie. A picture for which the encoder has no time is left out. Returns whether it is written.
    @discardableResult
    func append(_ picture: CVPixelBuffer, at time: CMTime) -> Bool {
        guard time > lastPicture, writer.status == .writing, video.isReadyForMoreMediaData,
              pictures.append(picture, withPresentationTime: time) else { return false }
        lastPicture = time
        return true
    }

    func append(_ sample: CMSampleBuffer, of sound: Sound, at time: CMTime) {
        guard writer.status == .writing else { return }
        tracks[sound]?.append(sample, at: time)
    }

    /// Nothing is to be heard until then.
    func appendSilence(of sound: Sound, until time: CMTime) {
        guard writer.status == .writing else { return }
        tracks[sound]?.fill(until: time)
    }

    /// The file is saved only as far as picture and sound go, and the writer keeps everything else in memory. So whoever has fallen silent must not
    /// hold up the others. `time` is now.
    func catchUp(with time: CMTime) {
        guard writer.status == .writing else { return }
        for track in tracks.values where time - track.end > Self.patience { track.fill(until: time - CMTime(value: 1, timescale: 1)) }
    }

    /// Completes the file. The last picture stays until `end`.
    func finish(isolation: isolated (any Actor)? = #isolation, at end: CMTime) async throws {
        guard writer.status == .writing else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        video.markAsFinished()
        tracks.values.forEach { $0.input.markAsFinished() }
        writer.endSession(atSourceTime: max(end, lastPicture))
        await writer.finishWriting()
        if let error { throw error }
    }

    /// Gives up and deletes the file.
    func cancel() {
        if writer.status == .writing { writer.cancelWriting() }
        try? FileManager.default.removeItem(at: file)
    }
}
