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

        /// How far the shadow reaches before it is invisible.
        var reach: Double { sigma * 2.8 }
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
    }

    public var cornerRadius: Double
    public var shadow: Shadow?
    public var backdrop: Backdrop?
    public var padding: Padding

    /// The corners of a system window, as a continuous curve.
    public static let systemCornerRadius = 16.0

    public init(cornerRadius: Double = 0, shadow: Shadow? = nil, backdrop: Backdrop? = nil, padding: Padding = Padding()) {
        self.cornerRadius = cornerRadius
        self.shadow = shadow
        self.backdrop = backdrop
        self.padding = padding
    }

    /// The look the user set up, or the one they picked for a single image.
    public init(preferences: Preferences, style: OutputStyle? = nil) {
        let shadow: Shadow? = switch preferences[Key.shadow] {
        case .system: .system
        case .soft: .soft
        case .none: nil
        }
        let radius = preferences[Key.followSystemCorners] ? Self.systemCornerRadius : preferences[Key.cornerRadius].clamped(to: 0...64)
        switch style ?? preferences[Key.outputStyle] {
        case .plain:
            self.init()
        case .transparent:
            self.init(cornerRadius: radius, shadow: shadow, padding: shadow.map(Padding.init(for:)) ?? Padding())
        case .backdrop:
            self.init(
                cornerRadius: radius, shadow: shadow,
                backdrop: Backdrop(preferences[Key.backdrop], solid: preferences[Key.backdropColor]),
                padding: Padding(all: preferences[Key.backdropPadding].clamped(to: 0...240)))
        }
    }

    /// Small images get smaller corners, or they would turn into pills.
    public func cornerRadius(forContent size: CGSize) -> Double {
        min(cornerRadius, min(size.width, size.height) * 0.13)
    }
}

extension Comparable {
    public func clamped(to range: ClosedRange<Self>) -> Self { min(max(self, range.lowerBound), range.upperBound) }
}

extension CGFloat {
    /// Unlike those of a range, these limits may cross each other. Then the lower one counts.
    public func clamped(_ low: CGFloat, _ high: CGFloat) -> CGFloat { Swift.min(Swift.max(self, low), Swift.max(low, high)) }
}
