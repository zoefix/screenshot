import ScreenshotKit
import SwiftUI

nonisolated extension Color {
    init(_ color: RGB) {
        self.init(.sRGB, red: Double(color.red) / 255, green: Double(color.green) / 255, blue: Double(color.blue) / 255)
    }
}

nonisolated extension LinearGradient {
    /// The colors as the core paints them: the first and the last one meet corners of the image, whatever its size.
    init(_ stops: [Backdrop.Stop], angle: Double, on size: CGSize) {
        let radians = angle * .pi / 180
        let direction = CGPoint(x: cos(radians), y: sin(radians))
        let reach = (abs(size.width * direction.x) + abs(size.height * direction.y)) / 2
        let offset = CGPoint(x: direction.x * reach / size.width, y: direction.y * reach / size.height)
        self.init(
            stops: stops.map { Gradient.Stop(color: Color($0.color), location: $0.position) },
            startPoint: UnitPoint(x: 0.5 - offset.x, y: 0.5 - offset.y),
            endPoint: UnitPoint(x: 0.5 + offset.x, y: 0.5 + offset.y))
    }
}

nonisolated extension RGB {
    /// Nil when the color cannot be expressed in sRGB.
    init?(_ color: CGColor) {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let parts = color.converted(to: space, intent: .defaultIntent, options: nil)?.components, parts.count >= 3
        else { return nil }
        let bytes = parts.prefix(3).map { UInt8(($0.clamped(to: 0...1) * 255).rounded()) }
        self.init(red: bytes[0], green: bytes[1], blue: bytes[2])
    }

    var cgColor: CGColor {
        CGColor(srgbRed: CGFloat(red) / 255, green: CGFloat(green) / 255, blue: CGFloat(blue) / 255, alpha: 1)
    }
}
