import CoreGraphics
import ScreenshotCore

extension Look {
    /// What the core has to draw around an image of this size in pixels. Where the look has a picture behind the image, there is the
    /// color that takes its place until somebody has loaded it. The line of text comes with `withWatermark`.
    public init(_ look: OutputLook, around content: (width: Int, height: Int), scale: Double, isShaped: Bool = false) {
        let size = CGSize(width: Double(content.width) / scale, height: Double(content.height) / scale)
        let padding = look.padding(around: size, scale: scale)
        self.init(
            scale: scale, cornerRadius: isShaped ? OutputLook.systemCornerRadius : look.cornerRadius(forContent: size), contentIsShaped: isShaped,
            shadowSigma: look.shadow?.sigma ?? 0, shadowOffsetY: look.shadow?.offsetY ?? 0, shadowOpacity: look.shadow?.opacity ?? 0,
            paddingTop: padding.top, paddingLeft: padding.left, paddingBottom: padding.bottom, paddingRight: padding.right,
            stops: look.backdrop?.stops ?? [], gradientAngle: look.backdrop?.angle ?? 0)
    }
}

extension Backdrop {
    /// Its colors as the core reads them.
    public var stops: [ColorStop] {
        switch self {
        case .gradient(let stops, _): stops.map { ColorStop(position: $0.position, $0.color) }
        case .wallpaper, .picture: [ColorStop(position: 0, Self.missing)]
        }
    }

    /// Of the gradient, in degrees.
    public var angle: Double { if case .gradient(_, let angle) = self { angle } else { 0 } }
}

extension ColorStop {
    public init(position: Double, _ color: RGB) {
        self.init(position: position, red: color.red, green: color.green, blue: color.blue)
    }
}
