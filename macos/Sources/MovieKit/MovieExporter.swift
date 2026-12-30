import AVFoundation
import ScreenshotKit

public enum MovieError: Error, Equatable {
    case badInput, failed
    /// It cannot be made as small as it was asked to be.
    case tooLarge
}

/// Makes a movie, an animation or a sound file out of a movie.
public enum MovieExporter {
    /// `wallpaper` is for a look with a picture as its backdrop, and has to cover the result. `progress` goes from 0 to 1. When this
    /// throws, also because its task was canceled, there is no file.
    public static func export(
        _ movie: URL, _ job: MovieJob, wallpaper: Bitmap? = nil, to file: URL, progress: @escaping @Sendable (Double) -> Void = { _ in }
    ) async throws {
        let source = try await MovieSource(movie, job)
        try? FileManager.default.removeItem(at: file)
        do {
            switch job.format {
            case .h264, .hevc, .mov, .proRes:
                try await MovieFileWriter(source: source, job: job, wallpaper: wallpaper, file: file, progress: progress).write()
            case .gif, .webp, .apng:
                try await AnimationWriter(source: source, job: job, wallpaper: wallpaper, file: file, progress: progress).write()
            case .m4a, .wav:
                try await SoundFileWriter(source: source, isCompressed: job.format == .m4a, file: file, progress: progress).write()
            }
        } catch {
            try? FileManager.default.removeItem(at: file)
            throw error
        }
        progress(1)
    }

    /// About how large the result will be. Goes by a few short parts of it, unless the movie is short itself.
    public static func estimate(_ movie: URL, _ job: MovieJob, wallpaper: Bitmap? = nil) async throws -> Int64 {
        let source = try await MovieSource(movie, job), start = source.range.start.seconds, length = source.range.duration.seconds
        let piece = job.format.isAnimation ? 0.8 : 1.5, count = 3
        guard length > piece * Double(count) * 1.5 else { return try await size(movie, job, wallpaper) }
        var bytes: Int64 = 0, part = job
        // The parts have no limit of their own. The whole has, and will not be larger.
        part.largestSize = nil
        for index in 0..<count {
            let middle = start + length * (Double(index) + 0.5) / Double(count)
            part.start = middle - piece / 2
            part.end = middle + piece / 2
            bytes += try await size(movie, part, wallpaper)
        }
        let whole = Int64(Double(bytes) * length / (piece * Double(count)))
        return min(whole, job.largestSize ?? .max)
    }

    /// How large the result is in pixels at full size, for a part of the picture with everything around it.
    public static func size(of picture: (width: Int, height: Int), _ look: OutputLook?, scale: Double) -> (width: Int, height: Int) {
        look.map { PictureStage.size(of: picture, $0, scale: scale) } ?? picture
    }

    private static func size(_ movie: URL, _ job: MovieJob, _ wallpaper: Bitmap?) async throws -> Int64 {
        let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString).appendingPathExtension(job.format.fileExtension)
        defer { try? FileManager.default.removeItem(at: file) }
        try await export(movie, job, wallpaper: wallpaper, to: file)
        return Int64(try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0)
    }

    /// A picture of the movie at a certain second, no larger than `size` in pixels.
    public static func picture(of movie: URL, at second: Double = 0, fitting size: CGSize) async throws -> CGImage {
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: movie))
        generator.appliesPreferredTrackTransform = true
        generator.maximumSize = size
        // Otherwise it may be one from seconds before.
        generator.requestedTimeToleranceBefore = .zero
        generator.requestedTimeToleranceAfter = .zero
        return try await generator.image(at: CMTime(seconds: second, preferredTimescale: 600)).image
    }
}

/// What there is to know about a movie before anything is done with it.
public struct MovieSummary: Sendable, Equatable {
    public var seconds: Double
    public var width: Int
    public var height: Int
    public var framesPerSecond: Double
    public var sounds: Int
    public var bytes: Int64

    public init(of movie: URL) async throws {
        let asset = AVURLAsset(url: movie, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
        guard let track = try await asset.loadTracks(withMediaType: .video).first else { throw MovieError.badInput }
        let (size, rate) = try await track.load(.naturalSize, .nominalFrameRate)
        seconds = try await asset.load(.duration).seconds
        (width, height) = (Int(size.width), Int(size.height))
        framesPerSecond = Double(rate)
        sounds = try await asset.loadTracks(withMediaType: .audio).count
        bytes = Int64(try movie.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0)
        guard seconds > 0, width > 0, height > 0 else { throw MovieError.badInput }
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
