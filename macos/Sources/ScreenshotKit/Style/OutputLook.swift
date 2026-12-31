import Foundation

/// How a finished image looks. Lengths are points.
public struct OutputLook: Codable, Sendable, Equatable {
    public struct Shadow: Codable, Sendable, Equatable {
        public var sigma: Double
        public var offsetY: Double
        public var opacity: Double

        /// Measured from the shadow of a system window (spec/UI.md 3).
        public static let system = Shadow(sigma: 20, offsetY: 18, opacity: 0.715)
        public static let soft = Shadow(sigma: 14, offsetY: 8, opacity: 0.3)

        /// How far the shadow reaches to the left and to the right before it is invisible.
        var reach: Double { sigma * 2.8 }

        /// The same shadow, larger or smaller as a whole, so that it reaches this far and nothing cuts it off. A smaller one is lighter as
        /// well, or it would look like a border. Nil when nothing is left.
        func reaching(_ distance: Double) -> Shadow? {
            guard distance > 0, reach > 0 else { return nil }
            let factor = distance / reach
            return Shadow(sigma: sigma * factor, offsetY: offsetY * factor, opacity: opacity * (1 + min(factor, 1)) / 2)
        }
    }

    public struct Padding: Codable, Sendable, Equatable {
        public var top = 0.0, left = 0.0, bottom = 0.0, right = 0.0
        public init() {}
        public init(all value: Double) { (top, left, bottom, right) = (value, value, value, value) }

        /// Just enough room for a shadow.
        public init(for shadow: Shadow) {
            top = max(0, shadow.reach - shadow.offsetY)
            bottom = shadow.reach + shadow.offsetY
            left = shadow.reach
            right = shadow.reach
        }

        /// With as much more on two opposite sides as the finished image needs for its ratio, in whole pixels and on both sides the
        /// same, so that the image stays in the middle. `content` is its size in points, `scale` the number of pixels in each of them.
        /// An image that is so long that no format could hold the result keeps its own shape.
        public func grown(to ratio: Double?, around content: CGSize, scale: Double) -> Padding {
            guard let ratio, ratio.isFinite, ratio > 0, scale > 0 else { return self }
            func pixels(_ points: Double) -> Double { (points * scale).rounded() }
            let width = pixels(left) + pixels(content.width) + pixels(right), height = pixels(top) + pixels(content.height) + pixels(bottom)
            let across = (max(height * ratio - width, 0) / 2).rounded(), down = (max(width / ratio - height, 0) / 2).rounded()
            guard max(width + 2 * across, height + 2 * down) <= OutputLook.longestSide * scale else { return self }
            var padding = Padding()
            padding.top = (pixels(top) + down) / scale
            padding.left = (pixels(left) + across) / scale
            padding.bottom = (pixels(bottom) + down) / scale
            padding.right = (pixels(right) + across) / scale
            return padding
        }
    }

    public var cornerRadius: Double
    public var shadow: Shadow?
    public var backdrop: Backdrop?
    /// At least. How much it is around a certain image depends on the ratio.
    public var padding: Padding
    /// Width divided by height of the finished image, nil for whatever comes of it.
    public var ratio: Double?
    /// A line of text below the image, nil for none.
    public var watermark: String?

    /// The corners of a system window, as a continuous curve.
    public static let systemCornerRadius = 16.0
    /// How much room the shadow of a transparent image may have on the left and on the right. The most is what a system window has.
    public static let shadowRoom = 0...Shadow.system.reach
    /// Nothing gets longer than this for its ratio. With two pixels for each point it is as much as WebP and HEIC can hold.
    public static let longestSide = 8191.0

    public init(
        cornerRadius: Double = 0, shadow: Shadow? = nil, backdrop: Backdrop? = nil, padding: Padding = Padding(), ratio: Double? = nil,
        watermark: String? = nil
    ) {
        self.cornerRadius = cornerRadius
        self.shadow = shadow
        self.backdrop = backdrop
        self.padding = padding
        self.ratio = ratio
        self.watermark = watermark
    }

    /// The look the user set up, or the one they picked for a single image.
    public init(preferences: Preferences, style: OutputStyle? = nil) {
        self.init(StyleSettings(preferences), style: style ?? preferences[Key.outputStyle])
    }

    public init(_ settings: StyleSettings, style: OutputStyle) {
        let shadow = Shadow(settings.shadow)
        let radius = settings.followsSystemCorners ? Self.systemCornerRadius : settings.cornerRadius.clamped(to: 0...64)
        switch style {
        case .plain:
            self.init()
        case .transparent:
            let fitted = shadow.flatMap { $0.reaching((settings.shadowRoom ?? $0.reach).clamped(to: Self.shadowRoom)) }
            self.init(cornerRadius: radius, shadow: fitted, padding: fitted.map(Padding.init(for:)) ?? Padding())
        case .backdrop:
            self.init(
                cornerRadius: radius, shadow: shadow,
                backdrop: Backdrop(settings.backdrop, solid: settings.color ?? "", picture: settings.picture ?? ""),
                padding: Padding(all: settings.padding.clamped(to: 0...240)), ratio: settings.ratio.value,
                watermark: Watermark.cleaned(settings.watermark))
        }
    }

    /// The room around an image of this size in points, which has so many pixels in each of them.
    public func padding(around content: CGSize, scale: Double) -> Padding { padding.grown(to: ratio, around: content, scale: scale) }

    /// Small images get smaller corners, or they would turn into pills.
    public func cornerRadius(forContent size: CGSize) -> Double {
        min(cornerRadius, min(size.width, size.height) * 0.13)
    }
}

extension OutputLook.Shadow {
    /// Nil for none.
    init?(_ choice: ShadowChoice) {
        switch choice {
        case .system: self = .system
        case .soft: self = .soft
        case .none: return nil
        }
    }
}

extension Comparable {
    public func clamped(to range: ClosedRange<Self>) -> Self { min(max(self, range.lowerBound), range.upperBound) }
}

extension CGFloat {
    /// Unlike those of a range, these limits may cross each other. Then the lower one counts.
    public func clamped(_ low: CGFloat, _ high: CGFloat) -> CGFloat { Swift.min(Swift.max(self, low), Swift.max(low, high)) }
}
