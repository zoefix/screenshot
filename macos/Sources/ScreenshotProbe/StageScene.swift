import AppKit

enum StageScene {
    static let button = CGRect(x: 300, y: 560, width: 150, height: 40)
    static let card = CGRect(x: 800, y: 190, width: 300, height: 360)
    static let selection = CGRect(x: 268, y: 168, width: 862, height: 472)

    static func draw(in area: CGRect, window: CGRect) {
        NSGradient(colors: [color(0x1A2A5C), color(0x4A5AA8), color(0x9C8AD0), color(0xF0B0A4)])!.draw(in: area, angle: 35)

        let shadow = NSShadow()
        shadow.shadowColor = .black.withAlphaComponent(0.45)
        shadow.shadowBlurRadius = 40
        shadow.shadowOffset = NSSize(width: 0, height: -18)
        NSGraphicsContext.saveGraphicsState()
        shadow.set()
        fill(window, 16, .white)
        NSGraphicsContext.restoreGraphicsState()

        color(0xF6F6F7).setFill()
        NSBezierPath(roundedRect: CGRect(x: window.minX, y: window.minY, width: window.width, height: 46), xRadius: 16, yRadius: 16).fill()
        CGRect(x: window.minX, y: window.minY + 24, width: window.width, height: 22).fill()
        for (index, light) in [0xFF5F57, 0xFEBC2E, 0x28C840].enumerated() {
            fill(CGRect(x: window.minX + 18 + CGFloat(index) * 20, y: window.minY + 17, width: 12, height: 12), 6, color(UInt32(light)))
        }
        fill(CGRect(x: window.midX - 160, y: window.minY + 9, width: 320, height: 28), 14, color(0xE9E9EC))
        text("aurora.example/docs", at: CGPoint(x: window.midX - 62, y: window.minY + 14), size: 13, color(0x5C5C64))

        text("Getting started with Aurora", at: CGPoint(x: 300, y: 196), size: 30, weight: .bold, color(0x1C1E26))
        text("Set up your workspace in three steps. No account required.", at: CGPoint(x: 300, y: 240), size: 15, color(0x6B707F))
        let steps = [
            ("Install the command line tools", "Works on every Mac. The download is about 12 MB."),
            ("Connect a project", "Point Aurora at any folder. It rebuilds only what you touched."),
            ("Share a preview", "Every build gets a private link that expires after 24 hours."),
        ]
        for (index, step) in steps.enumerated() {
            let y = 296 + CGFloat(index) * 84
            fill(CGRect(x: 300, y: y, width: 28, height: 28), 14, color(0xE4E9FC))
            text("\(index + 1)", at: CGPoint(x: 310, y: y + 5), size: 14, weight: .semibold, color(0x3860EC))
            text(step.0, at: CGPoint(x: 344, y: y + 2), size: 16, weight: .semibold, color(0x1C1E26))
            text(step.1, at: CGPoint(x: 344, y: y + 26), size: 13.5, color(0x6B707F))
        }
        fill(button, 10, color(0x3860EC))
        text("Create project", at: CGPoint(x: button.minX + 26, y: button.minY + 11), size: 14, weight: .semibold, .white)
        fill(CGRect(x: 466, y: 560, width: 140, height: 40), 10, color(0xEBEFFD))
        text("Read the docs", at: CGPoint(x: 491, y: 571), size: 14, weight: .medium, color(0x3860EC))

        fill(card, 18, color(0xF6F7FB))
        text("Build time", at: CGPoint(x: 824, y: 212), size: 15, weight: .semibold, color(0x1C1E26))
        text("Last 7 days", at: CGPoint(x: 824, y: 234), size: 12, color(0x6B707F))
        for (index, value) in [0.92, 0.78, 0.84, 0.6, 0.52, 0.44, 0.36].enumerated() {
            let height = 200 * value
            fill(CGRect(x: 826 + CGFloat(index) * 36, y: 490 - height, width: 22, height: height), 5, color(index == 6 ? 0x3860EC : 0xC9D5FA))
        }
        text("1.8 s average", at: CGPoint(x: 824, y: 508), size: 13, weight: .medium, color(0x3860EC))
    }

    private static func fill(_ rect: CGRect, _ radius: CGFloat, _ color: NSColor) {
        color.setFill()
        NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
    }

    private static func text(_ string: String, at point: CGPoint, size: CGFloat, weight: NSFont.Weight = .regular, _ color: NSColor) {
        (string as NSString).draw(at: point, withAttributes: [.font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: color])
    }

    private static func color(_ hex: UInt32) -> NSColor {
        NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}
