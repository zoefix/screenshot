import AVFoundation
import ScreenshotKit

public enum MovieError: Error, Equatable {
    case badInput, failed
    /// It cannot be made as small as it was asked to be.
    case tooLarge
}

/// Makes a movie, an animation or a sound file out of a movie.
public enum MovieExporter {
    /// `progress` goes from 0 to 1. When this throws, also because its task was canceled, there is no file.
    public static func export(_ movie: URL, _ job: MovieJob, to file: URL, progress: @escaping @Sendable (Double) -> Void = { _ in }) async throws {
        let source = try await MovieSource(movie, job)
        try? FileManager.default.removeItem(at: file)
        do {
            switch job.format {
            case .h264, .hevc: try await MovieFileWriter(source: source, job: job, file: file, progress: progress).write()
            case .gif, .webp, .apng: try await AnimationWriter(source: source, job: job, file: file, progress: progress).write()
            case .m4a: try await SoundFileWriter(source: source, file: file, progress: progress).write()
            }
        } catch {
            try? FileManager.default.removeItem(at: file)
            throw error
        }
        progress(1)
    }

    /// A picture of the movie at a certain second, no larger than `size` in pixels.
    public static func picture(of movie: URL, at second: Double = 0, fitting size: CGSize) async throws -> CGImage {
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: movie))
        generator.appliesPreferredTrackTransform = true
        generator.maximumSize = size
        return try await generator.image(at: CMTime(seconds: second, preferredTimescale: 600)).image
    }
}

typealias SampleProvider = AVAssetReaderOutput.Provider<CMReadySampleBuffer<CMSampleBuffer.DynamicContent>>

extension MovieSource {
    /// The pictures that are left, decoded one after the other.
    func pictures() throws -> sending (AVAssetReader, SampleProvider) {
        let reader = try AVAssetReader(asset: composition)
        let output = AVAssetReaderTrackOutput(
            track: video, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange])
        output.alwaysCopiesSampleData = false
        let provider = reader.outputProvider(for: output)
        try reader.start()
        return (reader, provider)
    }

    /// The pictures as they are in the file. Only right when nothing is cut off at the beginning.
    func encodedPictures() async throws -> sending (AVAssetReader, SampleProvider) {
        guard let track = try await asset.loadTracks(withMediaType: .video).first else { throw MovieError.badInput }
        let reader = try AVAssetReader(asset: asset), output = AVAssetReaderTrackOutput(track: track, outputSettings: nil)
        reader.timeRange = range
        output.alwaysCopiesSampleData = false
        let provider = reader.outputProvider(for: output)
        try reader.start()
        return (reader, provider)
    }

    /// All sounds that are left, mixed into one.
    func sound() throws -> sending (AVAssetReader, SampleProvider)? {
        guard !sounds.isEmpty else { return nil }
        let reader = try AVAssetReader(asset: composition)
        let output = AVAssetReaderAudioMixOutput(audioTracks: sounds, audioSettings: [
            AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2, AVLinearPCMBitDepthKey: 32,
            AVLinearPCMIsFloatKey: true, AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false,
        ])
        output.audioMix = volumes
        output.audioTimePitchAlgorithm = .spectral
        output.alwaysCopiesSampleData = false
        let provider = reader.outputProvider(for: output)
        try reader.start()
        return (reader, provider)
    }
}
