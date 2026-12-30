import Foundation
import ScreenshotKit

/// The size, the rate and the bits of pictures that are written anew.
struct PicturePlan: Equatable {
    /// Below this many bits for each pixel, smaller pictures look better than bad ones.
    private static let fewestBits = 0.012
    /// What encoders in hardware can do: the longer and the shorter side.
    private static func limits(_ codec: VideoCodec) -> (long: Double, short: Double) { codec == .h264 ? (4096, 2304) : (8192, 4320) }

    private(set) var format: VideoFormat

    init(_ source: MovieSource, _ job: MovieJob) throws {
        let size = source.size(job)
        try self.init(
            width: size.width, height: size.height, framesPerSecond: source.framesPerSecond * job.speed, bitRate: source.bitRate * job.speed,
            seconds: source.duration.seconds, hasSound: !source.sounds.isEmpty, job)
    }

    /// Everything but the job is what is there now.
    init(width: Int, height: Int, framesPerSecond: Double, bitRate: Double, seconds: Double, hasSound: Bool, _ job: MovieJob) throws {
        let codec: VideoCodec = job.format == .h264 ? .h264 : .hevc, limits = Self.limits(codec)
        let long = Double(max(width, height)), short = Double(min(width, height))
        let scale = min(1, Double(max(job.width ?? width, 2)) / Double(width), limits.long / long, limits.short / short)
        let rate = min(max(framesPerSecond.rounded(), 1), Double(max(job.framesPerSecond ?? 60, 1)))
        format = VideoFormat(width: Self.even(Double(width) * scale), height: Self.even(Double(height) * scale), framesPerSecond: Int(rate), codec: codec)
        format.hasAlpha = job.format.hasTransparency && job.look != nil && job.look?.backdrop == nil
        format.isLossless = job.format == .proRes
        // More bits than the source has would not make it any better. What is around the picture hardly needs any.
        let enough = bitRate * scale * scale * 1.5
        if enough > 0 { format.bitRate = min(format.bitRate, max(Int(enough), 300_000)) }
        guard let largest = job.largestSize else { return }
        let available = Double(largest) * 8 * 0.95 / max(seconds, 0.1) - (hasSound ? 160_000 : 0)
        guard available >= 40_000 else { throw MovieError.tooLarge }
        if available < Double(format.bitRate) { limit(to: available) }
    }

    /// For another try, when the file has become larger than it may be. `ratio` is what it may be compared with what it is.
    mutating func shrink(by ratio: Double) { limit(to: Double(format.bitRate) * ratio * 0.94) }

    private mutating func limit(to bitRate: Double) {
        format.bitRate = max(Int(bitRate), 30_000)
        if bitsPerPixel < Self.fewestBits, format.framesPerSecond > 30 { format.framesPerSecond = 30 }
        guard bitsPerPixel < Self.fewestBits else { return }
        let scale = max((bitsPerPixel / Self.fewestBits).squareRoot(), 0.2)
        format.width = Self.even(Double(format.width) * scale)
        format.height = Self.even(Double(format.height) * scale)
    }

    private var bitsPerPixel: Double { Double(format.bitRate) / Double(format.width * format.height * format.framesPerSecond) }

    static func even(_ value: Double) -> Int { max(Int((value / 2).rounded()) * 2, 2) }
}

/// Leaves out pictures that come too fast after each other.
struct PictureThinner {
    private let interval: Double
    private var due = -Double.infinity

    init(framesPerSecond: Double) { interval = 1 / framesPerSecond }

    mutating func keeps(_ time: Double) -> Bool {
        // A little early is in time: pictures never come at exactly even distances.
        guard time >= due - interval * 0.2 else { return false }
        // The beat goes on, unless there was nothing for a while.
        due = (time - due > interval * 0.5 ? time : due) + interval
        return true
    }
}
