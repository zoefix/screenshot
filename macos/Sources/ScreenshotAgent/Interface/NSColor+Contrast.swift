import AppKit
import ScreenshotKit

extension NSColor {
    // Lighter than those of the system, to be readable on dark glass above anything.
    static let success = NSColor(srgbRed: 0.55, green: 0.95, blue: 0.68, alpha: 1)
    static let warning = NSColor(srgbRed: 1, green: 0.87, blue: 0.36, alpha: 1)

    /// The same color, only as much darker as it takes to see something white on it. That of the system may be yellow.
    var underWhite: NSColor {
        let wanted: CGFloat = AccessOptions.current.isContrasting ? 4.5 : 3
        var color = usingColorSpace(.sRGB) ?? self
        for _ in 0..<24 where color.contrastToWhite < wanted { color = color.blended(withFraction: 0.06, of: .black) ?? color }
        return color
    }

    /// From 1 to 21, counted like WCAG does.
    var contrastToWhite: CGFloat {
        guard let color = usingColorSpace(.sRGB) else { return 1 }
        let light = [color.redComponent, color.greenComponent, color.blueComponent].map { part in
            part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4)
        }
        return 1.05 / (0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2] + 0.05)
    }
}
