import CoreGraphics
import ScreenshotKit

/// The preferences an export depends on, read once so a change halfway through cannot mix two of them.
public struct ExportSettings: Sendable {
    public var look: OutputLook
    public var format: ImageFormat
    public var quality: Double
    public var scale: ImageScale
    public var colorProfile: ColorProfile

    @MainActor
    public init(_ preferences: Preferences, style: OutputStyle) {
        look = OutputLook(preferences: preferences, style: style)
        format = preferences[Key.imageFormat]
        quality = preferences[Key.imageQuality].clamped(to: 0.1...1)
        scale = preferences[Key.imageScale]
        colorProfile = preferences[Key.colorProfile]
    }

    /// The colors of the finished image of something on this display.
    public func colorSpace(of display: CGDirectDisplayID) -> CGColorSpace {
        guard colorProfile == .srgb, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return CGDisplayCopyColorSpace(display) }
        return sRGB
    }
}

extension ExportLook {
    public init(_ look: OutputLook, contentSize: CGSize) {
        var stops: [Stop] = [], angle = 0.0
        if case .gradient(let colors, let direction) = look.backdrop {
            stops = colors.map { Stop(position: $0.position, color: $0.color) }
            angle = direction
        }
        self.init(
            cornerRadius: look.cornerRadius(forContent: contentSize), shadowSigma: look.shadow?.sigma ?? 0, shadowOffsetY: look.shadow?.offsetY ?? 0,
            shadowOpacity: look.shadow?.opacity ?? 0, paddingTop: look.padding.top, paddingLeft: look.padding.left,
            paddingBottom: look.padding.bottom, paddingRight: look.padding.right, stops: stops, gradientAngle: angle)
    }
}
