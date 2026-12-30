import Foundation

/// A long capture: pictures of an area that scrolls, put together to one image.
public struct StitchJob: Codable, Sendable, Equatable {
    /// Of every picture, in pixels.
    public var width: Int
    public var height: Int
    public var isHorizontal: Bool
    /// Pixels per point.
    public var scale: Double

    public init(width: Int, height: Int, isHorizontal: Bool, scale: Double) {
        self.width = width
        self.height = height
        self.isHorizontal = isHorizontal
        self.scale = scale
    }
}

public struct StitchProgress: Codable, Sendable, Equatable {
    public enum Result: String, Codable, Sendable {
        case appended, unchanged
        /// Scrolled too fast: nothing overlaps. The next pictures may fit again.
        case lost
        /// The image cannot get any longer.
        case full
    }

    public var result: Result
    /// Of the long image so far, in pixels along the direction of scrolling.
    public var length: Int
    /// Where the last picture that fitted begins in it.
    public var position: Int

    public init(result: Result, length: Int, position: Int) {
        self.result = result
        self.length = length
        self.position = position
    }
}

/// What to make of a long capture in the end.
public struct StitchExport: Codable, Sendable, Equatable {
    public var look: ExportLook
    public var file: EncodeJob
    /// One pixel per point instead of the scale of the display.
    public var isReduced: Bool

    public init(look: ExportLook, file: EncodeJob, isReduced: Bool) {
        self.look = look
        self.file = file
        self.isReduced = isReduced
    }
}

/// `ScreenshotCore.Look` as another process receives it, without the picture behind the image.
public struct ExportLook: Codable, Sendable, Equatable {
    public struct Stop: Codable, Sendable, Equatable {
        public var position: Double
        public var color: RGB

        public init(position: Double, color: RGB) {
            self.position = position
            self.color = color
        }
    }

    public var cornerRadius: Double
    public var shadowSigma: Double
    public var shadowOffsetY: Double
    public var shadowOpacity: Double
    public var paddingTop: Double
    public var paddingLeft: Double
    public var paddingBottom: Double
    public var paddingRight: Double
    public var stops: [Stop]
    public var gradientAngle: Double

    public init(
        cornerRadius: Double, shadowSigma: Double, shadowOffsetY: Double, shadowOpacity: Double, paddingTop: Double,
        paddingLeft: Double, paddingBottom: Double, paddingRight: Double, stops: [Stop], gradientAngle: Double
    ) {
        self.cornerRadius = cornerRadius
        self.shadowSigma = shadowSigma
        self.shadowOffsetY = shadowOffsetY
        self.shadowOpacity = shadowOpacity
        self.paddingTop = paddingTop
        self.paddingLeft = paddingLeft
        self.paddingBottom = paddingBottom
        self.paddingRight = paddingRight
        self.stops = stops
        self.gradientAngle = gradientAngle
    }
}
