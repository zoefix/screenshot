import AVFoundation
import ScreenshotKit

/// A movie together with everything that was decided about it, ready to be read. Nothing changes it afterwards, so its
/// pictures and its sound may be read at the same time.
struct MovieSource: @unchecked Sendable {
    let asset: AVURLAsset
    /// The part of the original that is left.
    let range: CMTimeRange
    /// The same part as a movie of its own, at the new speed.
    let composition: AVComposition
    let video: AVCompositionTrack
    let sounds: [AVCompositionTrack]
    let volumes: AVAudioMix?
    let duration: CMTime
    /// Of the pictures in the file.
    let width: Int
    let height: Int
    let framesPerSecond: Double
    let bitRate: Double
    let videoFormat: CMFormatDescription
    let soundFormats: [CMFormatDescription]
    /// The part of the picture that is left, or nil for all of it.
    let crop: CGRect?
    let isFromBeginning: Bool
    let speed: Double

    init(_ file: URL, _ job: MovieJob) async throws {
        guard (0.1...20).contains(job.speed), (0.5...8).contains(job.scale) else { throw MovieError.badInput }
        asset = AVURLAsset(url: file, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
        guard let original = try await asset.loadTracks(withMediaType: .video).first,
              let format = try await original.load(.formatDescriptions).first else { throw MovieError.badInput }
        let length = try await asset.load(.duration), loaded = try await original.load(.naturalSize, .nominalFrameRate, .estimatedDataRate)
        let start = min(max(job.start ?? 0, 0), length.seconds), end = min(max(job.end ?? .infinity, start), length.seconds)
        guard end - start >= 0.05 else { throw MovieError.badInput }
        let range = CMTimeRange(
            start: CMTime(seconds: start, preferredTimescale: 90_000), end: job.end == nil ? length : CMTime(seconds: end, preferredTimescale: 90_000))
        self.range = range
        isFromBeginning = start == 0
        speed = job.speed
        (width, height) = (Int(loaded.0.width), Int(loaded.0.height))
        framesPerSecond = Double(loaded.1)
        bitRate = Double(loaded.2)
        videoFormat = format
        crop = try Self.crop(job.crop, width: Int(loaded.0.width), height: Int(loaded.0.height))

        let composition = AVMutableComposition(), duration = CMTimeMultiplyByFloat64(range.duration, multiplier: 1 / job.speed)
        self.duration = duration
        func add(_ track: AVAssetTrack) throws -> AVMutableCompositionTrack {
            guard let copy = composition.addMutableTrack(withMediaType: track.mediaType, preferredTrackID: kCMPersistentTrackID_Invalid) else {
                throw MovieError.failed
            }
            try copy.insertTimeRange(range, of: track, at: .zero)
            if job.speed != 1 { copy.scaleTimeRange(CMTimeRange(start: .zero, duration: range.duration), toDuration: duration) }
            return copy
        }
        video = try add(original)
        var sounds: [AVMutableCompositionTrack] = [], parameters: [AVMutableAudioMixInputParameters] = [], formats: [CMFormatDescription] = []
        for (index, track) in try await asset.loadTracks(withMediaType: .audio).enumerated() {
            let volume = index < job.volumes.count ? min(max(job.volumes[index], 0), 2) : 1
            // What nobody is to hear must not be in the file either.
            guard volume > 0 else { continue }
            let sound = try add(track)
            sounds.append(sound)
            formats += try await track.load(.formatDescriptions).prefix(1)
            let input = AVMutableAudioMixInputParameters(track: sound)
            input.setVolume(Float(volume), at: .zero)
            input.audioTimePitchAlgorithm = .spectral
            parameters.append(input)
        }
        self.sounds = sounds
        soundFormats = formats
        if sounds.count == 1, job.speed == 1, job.volumes.allSatisfy({ $0 == 1 || $0 == 0 }) {
            volumes = nil
        } else {
            let mix = AVMutableAudioMix()
            mix.inputParameters = parameters
            volumes = mix
        }
        self.composition = composition
    }

    var codec: MovieJob.Format? {
        switch videoFormat.mediaSubType {
        case .h264: .h264
        case .hevc: .hevc
        default: nil
        }
    }

    /// The size of what is left of the pictures.
    var pictureSize: (width: Int, height: Int) { crop.map { (Int($0.width), Int($0.height)) } ?? (width, height) }

    /// The size of the result as long as nobody wants it smaller.
    func size(_ job: MovieJob) -> (width: Int, height: Int) {
        job.look.map { PictureStage.size(of: pictureSize, $0, scale: job.scale) } ?? pictureSize
    }

    /// Even numbers, because two pixels in each direction share their color.
    private static func crop(_ crop: CGRect?, width: Int, height: Int) throws -> CGRect? {
        guard let crop else { return nil }
        guard crop.minX.isFinite, crop.minY.isFinite, crop.width.isFinite, crop.height.isFinite else { throw MovieError.badInput }
        func even(_ value: CGFloat) -> CGFloat { (value / 2).rounded() * 2 }
        let bounds = CGRect(x: 0, y: 0, width: width / 2 * 2, height: height / 2 * 2)
        let area = CGRect(x: even(crop.minX), y: even(crop.minY), width: even(crop.width), height: even(crop.height)).intersection(bounds)
        guard area.width >= 2, area.height >= 2 else { throw MovieError.badInput }
        return area.size == CGSize(width: width, height: height) ? nil : area
    }
}
