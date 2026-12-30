import CoreGraphics
import Foundation

/// What to make of a movie: a part of it, faster, smaller, or in another format.
public struct MovieJob: Codable, Sendable, Equatable {
    public enum Format: String, Codable, Sendable, CaseIterable {
        case h264, hevc
        /// HEVC as well, but in the container that may have pictures one can see through.
        case mov
        /// For editing: every picture stands for itself, and no detail is lost. Very large.
        case proRes = "prores"
        case gif, webp, apng
        /// Only the sound, compressed or as it is.
        case m4a, wav

        public var fileExtension: String {
            switch self {
            case .h264, .hevc: "mp4"
            case .mov, .proRes: "mov"
            case .apng: "png"
            case .gif, .webp, .m4a, .wav: rawValue
            }
        }

        public var isAnimation: Bool { [.gif, .webp, .apng].contains(self) }
        public var isSound: Bool { self == .m4a || self == .wav }
        public var hasTransparency: Bool { [.mov, .proRes, .webp, .apng].contains(self) }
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
    /// Of the result, in pixels, with everything around the picture. The height follows from it. Never larger than it would
    /// be at full size.
    public var width: Int?
    /// At most this many pictures per second.
    public var framesPerSecond: Int?
    /// 0 to 1, for animations.
    public var quality: Double
    /// The movie must not get larger than this. Its bit rate, and if need be its size, follow from it.
    public var largestSize: Int64?
    /// Round corners, a shadow, a backdrop and a line of text around the picture. Nil leaves it as it is.
    public var look: OutputLook?
    /// Pixels per point of the source, for the lengths of the look.
    public var scale: Double

    public init(
        start: Double? = nil, end: Double? = nil, crop: CGRect? = nil, speed: Double = 1, volumes: [Double] = [], format: Format = .h264,
        width: Int? = nil, framesPerSecond: Int? = nil, quality: Double = 0.8, largestSize: Int64? = nil, look: OutputLook? = nil, scale: Double = 2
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
        self.look = look
        self.scale = scale
    }
}
