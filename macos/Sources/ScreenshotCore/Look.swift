import CScreenshotCore

/// The finished look of an image: rounded corners, a shadow, a backdrop and a stamp. Lengths are points.
public struct Look: Sendable {
    /// A small picture, such as a line of text. Has to stay valid as long as the look is in use.
    public struct Stamp: Sendable {
        public var image: PixelImage
        /// Where it begins on the canvas, in pixels. All of it has to lie there.
        public var left: Int
        public var top: Int

        public init(image: PixelImage, left: Int, top: Int) {
            self.image = image
            self.left = left
            self.top = top
        }
    }

    /// Pixels per point.
    public var scale: Double
    /// The radius of the system's continuous curve; 0 keeps square corners.
    public var cornerRadius: Double
    /// The image's own transparency has the corners already; the radius then shapes only the shadow.
    public var contentIsShaped: Bool
    /// The standard deviation of the Gaussian.
    public var shadowSigma: Double
    /// Positive is down.
    public var shadowOffsetY: Double
    /// Black; 0 means no shadow.
    public var shadowOpacity: Double
    public var paddingTop: Double
    public var paddingLeft: Double
    public var paddingBottom: Double
    public var paddingRight: Double
    /// No stop leaves the canvas transparent, one fills it, more make a linear gradient. In order of their positions.
    public var stops: [ColorStop]
    /// Degrees clockwise; 0 runs left to right, 90 top to bottom.
    public var gradientAngle: Double
    /// Takes the place of the stops, scaled to cover the canvas. Has to stay valid as long as the look is in use.
    public var backdrop: PixelImage?
    /// Lies over everything else.
    public var stamp: Stamp?

    public init(
        scale: Double = 1, cornerRadius: Double = 0, contentIsShaped: Bool = false, shadowSigma: Double = 0,
        shadowOffsetY: Double = 0, shadowOpacity: Double = 0, paddingTop: Double = 0, paddingLeft: Double = 0,
        paddingBottom: Double = 0, paddingRight: Double = 0, stops: [ColorStop] = [], gradientAngle: Double = 0,
        backdrop: PixelImage? = nil, stamp: Stamp? = nil
    ) {
        self.scale = scale
        self.cornerRadius = cornerRadius
        self.contentIsShaped = contentIsShaped
        self.shadowSigma = shadowSigma
        self.shadowOffsetY = shadowOffsetY
        self.shadowOpacity = shadowOpacity
        self.paddingTop = paddingTop
        self.paddingLeft = paddingLeft
        self.paddingBottom = paddingBottom
        self.paddingRight = paddingRight
        self.stops = stops
        self.gradientAngle = gradientAngle
        self.backdrop = backdrop
        self.stamp = stamp
    }
}

/// A color at a position from 0 to 1 along a gradient.
public struct ColorStop: Hashable, Sendable {
    public var position: Double
    public var red: UInt8
    public var green: UInt8
    public var blue: UInt8
    public var alpha: UInt8

    public init(position: Double, red: UInt8, green: UInt8, blue: UInt8, alpha: UInt8 = 255) {
        self.position = position
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }
}

extension Look {
    /// Calls `body` with the look as the core reads it. The pointer is valid only until `body` returns.
    func withCore(_ body: (UnsafePointer<ScLook>) -> ScStatus) -> ScStatus {
        let colors = stops.map {
            ScColorStop(position: $0.position, red: $0.red, green: $0.green, blue: $0.blue, alpha: $0.alpha)
        }
        return colors.withUnsafeBufferPointer { colors in
            let look = ScLook(
                scale: scale, corner_radius: cornerRadius, content_is_shaped: contentIsShaped,
                shadow_sigma: shadowSigma, shadow_offset_y: shadowOffsetY, shadow_opacity: shadowOpacity,
                padding_top: paddingTop, padding_left: paddingLeft, padding_bottom: paddingBottom,
                padding_right: paddingRight, stops: colors.baseAddress, stop_count: colors.count,
                gradient_angle: gradientAngle, backdrop: backdrop?.core ?? ScImage(), stamp: stamp?.image.core ?? ScImage(),
                stamp_left: stamp?.left ?? 0, stamp_top: stamp?.top ?? 0)
            return withUnsafePointer(to: look, body)
        }
    }
}

extension PixelImage {
    var core: ScImage {
        ScImage(data: data.assumingMemoryBound(to: UInt8.self), width: width, height: height, stride: stride)
    }
}
