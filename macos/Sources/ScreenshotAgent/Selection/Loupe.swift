import AppKit
import ScreenshotCore
import ScreenshotKit

/// Magnifies the pixels around the pointer. Shows the frozen picture's own memory, so it costs nothing extra.
final class Loupe: NSView {
    private static let cells = 15
    private static let cell: CGFloat = 8
    private static let side = CGFloat(cells) * cell
    static let size = CGSize(width: side, height: side + 40)

    private let lens = CALayer()
    private let grid = CAShapeLayer()
    private let center = CAShapeLayer()
    private let swatch = CALayer()
    private let colorLabel = NSTextField.plain(size: 11.5, weight: .semibold, digits: true, color: .white)
    private let positionLabel = NSTextField.plain(size: 10.5, digits: true, color: .white.withAlphaComponent(0.76))
    private weak var picture: Bitmap?

    override var isFlipped: Bool { true }

    init() {
        super.init(frame: CGRect(origin: .zero, size: Self.size))
        wantsLayer = true
        let layer = CALayer()
        self.layer = layer
        layer.backgroundColor = NSColor(white: 0.11, alpha: 0.94).cgColor
        layer.cornerRadius = 14
        layer.cornerCurve = .continuous
        layer.borderWidth = 1
        layer.borderColor = NSColor.white.withAlphaComponent(0.55).cgColor
        layer.shadowColor = .black
        layer.shadowOpacity = 0.4
        layer.shadowRadius = 12
        layer.shadowOffset = CGSize(width: 0, height: 5)

        lens.frame = CGRect(x: 0, y: 0, width: Self.side, height: Self.side)
        lens.magnificationFilter = .nearest
        lens.contentsGravity = .resize
        lens.cornerRadius = 14
        lens.cornerCurve = .continuous
        lens.maskedCorners = [.layerMinXMinYCorner, .layerMaxXMinYCorner]
        lens.masksToBounds = true
        layer.addSublayer(lens)

        let lines = CGMutablePath()
        for index in 1..<Self.cells {
            let position = CGFloat(index) * Self.cell
            lines.move(to: CGPoint(x: position, y: 0))
            lines.addLine(to: CGPoint(x: position, y: Self.side))
            lines.move(to: CGPoint(x: 0, y: position))
            lines.addLine(to: CGPoint(x: Self.side, y: position))
        }
        grid.path = lines
        grid.strokeColor = NSColor(white: 0.5, alpha: 0.18).cgColor
        grid.lineWidth = 0.5
        lens.addSublayer(grid)

        let middle = CGFloat(Self.cells / 2) * Self.cell
        center.path = CGPath(rect: CGRect(x: middle, y: middle, width: Self.cell, height: Self.cell), transform: nil)
        center.fillColor = nil
        center.strokeColor = .white
        center.lineWidth = 1.5
        center.shadowOpacity = 0.8
        center.shadowRadius = 1
        center.shadowOffset = .zero
        lens.addSublayer(center)

        swatch.frame = CGRect(x: 10, y: Self.side + 7, width: 11, height: 11)
        swatch.cornerRadius = 3
        swatch.borderWidth = 0.5
        swatch.borderColor = NSColor.white.withAlphaComponent(0.6).cgColor
        layer.addSublayer(swatch)
        colorLabel.frame = CGRect(x: 25, y: Self.side + 4, width: Self.side - 30, height: 16)
        positionLabel.frame = CGRect(x: 8, y: Self.side + 20, width: Self.side - 16, height: 15)
        addSubview(colorLabel)
        addSubview(positionLabel)
        setAccessibilityElement(true)
        setAccessibilityRole(.image)
        setAccessibilityLabel(L("marks.tool.magnifier"))
        setAccessibilityHelp(L("keys.copyColor") + ", " + L("access.key", "C"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    // The pixels are nothing for VoiceOver, but their color is.
    override func accessibilityValue() -> Any? { colorLabel.stringValue + ", " + positionLabel.stringValue }
    override func accessibilityChildren() -> [Any]? { [] }

    /// Shows the surroundings of a pixel and returns the text for its color.
    @discardableResult
    func show(_ frame: Frame, x: Int, y: Int, notation: ColorFormat) -> String? {
        if picture !== frame.picture {
            picture = frame.picture
            lens.contents = frame.picture.surface
        }
        let width = CGFloat(frame.picture.width), height = CGFloat(frame.picture.height), half = CGFloat(Self.cells / 2)
        lens.contentsRect = CGRect(
            x: (CGFloat(x) - half) / width, y: (CGFloat(y) - half) / height,
            width: CGFloat(Self.cells) / width, height: CGFloat(Self.cells) / height)
        positionLabel.stringValue = "\(x), \(y)"
        guard let color = frame.picture.color(x: x, y: y) else { return nil }
        let text = ColorText.string(color, notation)
        colorLabel.stringValue = text
        swatch.backgroundColor = CGColor(
            srgbRed: CGFloat(color.red) / 255, green: CGFloat(color.green) / 255, blue: CGFloat(color.blue) / 255, alpha: 1)
        return text
    }

    func release() {
        picture = nil
        lens.contents = nil
    }
}

enum ColorText {
    static func string(_ color: (red: UInt8, green: UInt8, blue: UInt8), _ notation: ColorFormat) -> String {
        let style: ColorNotation = switch notation {
        case .hex: .hex
        case .rgb: .rgb
        case .oklch: .oklch
        }
        return formatColor(red: color.red, green: color.green, blue: color.blue, notation: style)
    }
}
