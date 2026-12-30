import AVFoundation
import MovieKit
import ScreenshotKit

/// Writes pictures and sounds into a movie while they arrive. What is older than a second stays playable even if the
/// process or the Mac comes to a sudden end. Only one thread may use it at a time.
final class MovieWriter {
    typealias Sound = RecordResult.Sound

    let file: URL
    let sounds: [Sound]
    private(set) var lostPictures = 0

    private let writer: AVAssetWriter
    private let video: AVAssetWriterInput
    private let pictures: AVAssetWriterInputPixelBufferAdaptor
    private let tracks: [Sound: AVAssetWriterInput]
    private var lastPicture = CMTime.negativeInfinity
    private var lastSound: [Sound: CMTime] = [:]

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
            return (sound, input)
        })
        for sound in sounds { writer.add(tracks[sound]!) }
        guard writer.startWriting() else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        writer.startSession(atSourceTime: .zero)
    }

    /// What went wrong, if anything did.
    var error: (any Error)? { writer.status == .failed ? writer.error ?? CocoaError(.fileWriteUnknown) : nil }

    /// `time` is that of the movie. A picture for which the encoder has no time is left out.
    func append(_ picture: CVPixelBuffer, at time: CMTime) {
        guard time > lastPicture, writer.status == .writing else { return }
        guard video.isReadyForMoreMediaData, pictures.append(picture, withPresentationTime: time) else {
            lostPictures += 1
            return
        }
        lastPicture = time
    }

    func append(_ sample: CMSampleBuffer, of sound: Sound, at time: CMTime) {
        guard let input = tracks[sound], input.isReadyForMoreMediaData, writer.status == .writing,
              time > lastSound[sound] ?? .negativeInfinity else { return }
        let timing = CMSampleTimingInfo(duration: CMTime(value: 1, timescale: sample.sampleRate), presentationTimeStamp: time, decodeTimeStamp: .invalid)
        guard let moved = try? CMSampleBuffer(copying: sample, withNewTiming: [timing]), input.append(moved) else { return }
        lastSound[sound] = time
    }

    /// Completes the file. The last picture stays until `end`.
    nonisolated(nonsending) func finish(at end: CMTime) async throws {
        guard writer.status == .writing else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        video.markAsFinished()
        tracks.values.forEach { $0.markAsFinished() }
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

extension CMSampleBuffer {
    var sampleRate: CMTimeScale {
        CMTimeScale(formatDescription?.audioStreamBasicDescription?.mSampleRate ?? 48_000)
    }
}
