import CoreGraphics
import Foundation

/// What to make of a movie: a part of it, faster, smaller, or in another format.
public struct MovieJob: Codable, Sendable, Equatable {
    public enum Format: String, Codable, Sendable, CaseIterable {
        case h264, hevc, gif, webp, apng
        /// Only the sound.
        case m4a

        public var fileExtension: String { self == .h264 || self == .hevc ? "mp4" : rawValue == "apng" ? "png" : rawValue }
        public var isAnimation: Bool { [.gif, .webp, .apng].contains(self) }
    }

    /// The part to keep, in seconds. Nil keeps everything from the beginning or until the end.
    public var start: Double?
    public var end: Double?
    /// The part of the picture to keep, in pixels from the top left corner.
    public var crop: CGRect?
    /// 2 plays twice as fast. The pitch of the sound stays the same.
    public var speed: Double
    /// For each sound track, from 0 to 2. Tracks beyond the end of the list keep their volume.
    public var volumes: [Double]
    public var format: Format
    /// Of the result, in pixels. The height follows from it. Never larger than the source.
    public var width: Int?
    /// At most this many pictures per second.
    public var framesPerSecond: Int?
    /// 0 to 1, for animations.
    public var quality: Double
    /// The movie must not get larger than this. Its bit rate, and if need be its size, follow from it.
    public var largestSize: Int64?

    public init(
        start: Double? = nil, end: Double? = nil, crop: CGRect? = nil, speed: Double = 1, volumes: [Double] = [], format: Format = .h264,
        width: Int? = nil, framesPerSecond: Int? = nil, quality: Double = 0.8, largestSize: Int64? = nil
    ) {
        self.start = start
        self.end = end
        self.crop = crop
        self.speed = speed
        self.volumes = volumes
        self.format = format
        self.width = width
        self.framesPerSecond = framesPerSecond
        self.quality = quality
        self.largestSize = largestSize
    }
}
