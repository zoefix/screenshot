import AppKit
import CoreText
import ScreenshotCore
import ScreenshotKit
@testable import ReaderKit

/// Where the scenes are drawn, in points from the top left corner. Remembers every text.
final class SceneCanvas {
    enum Edge { case leading, center, trailing }

    static let scale: CGFloat = 2

    let size: CGSize
    private(set) var known: [TranslationScene.Known] = []
    /// What the texts mean, for somebody who has to translate them.
    private(set) var phrases: [Phrase] = []
    private let way: TranslationWay
    private let context: CGContext
    /// Without any text there is only the background, to tell the letters from it.
    private let hasText: Bool

    init?(_ size: CGSize, way: TranslationWay, hasText: Bool) {
        let width = Int(size.width * Self.scale), height = Int(size.height * Self.scale)
        guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB), let context = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: sRGB, bitmapInfo: Bitmap.info.rawValue)
        else { return nil }
        self.size = size
        self.way = way
        self.context = context
        self.hasText = hasText
        context.setAllowsFontSmoothing(true)
        context.setShouldSmoothFonts(true)
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: Self.scale, y: -Self.scale)
    }

    var whole: CGRect { CGRect(origin: .zero, size: size) }

    /// What has been drawn, in shared memory like a capture.
    func picture() -> Bitmap? {
        context.flush()
        guard let space = context.colorSpace, let data = context.data,
              let picture = Bitmap(width: context.width, height: context.height, colorSpace: space) else { return nil }
        picture.write { bytes, stride in
            for row in 0..<context.height { memcpy(bytes + row * stride, data + row * context.bytesPerRow, context.width * 4) }
        }
        return picture
    }

    // MARK: Shapes

    func fill(_ rect: CGRect, _ color: UInt32, radius: CGFloat = 0, alpha: CGFloat = 1) {
        context.setFillColor(Self.color(color, alpha: alpha))
        context.addPath(Self.outline(rect, radius))
        context.fillPath()
    }

    func stroke(_ rect: CGRect, _ color: UInt32, radius: CGFloat = 0, width: CGFloat = 1) {
        context.setStrokeColor(Self.color(color))
        context.setLineWidth(width)
        context.addPath(Self.outline(rect.insetBy(dx: width / 2, dy: width / 2), radius))
        context.strokePath()
    }

    /// Core Graphics ends the process when a radius is larger than half of a side.
    private static func outline(_ rect: CGRect, _ radius: CGFloat) -> CGPath {
        let radius = min(radius, rect.width / 2, rect.height / 2)
        return CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
    }

    func gradient(_ rect: CGRect, _ colors: [UInt32]) {
        let parts = colors.map { Self.color($0) } as CFArray
        guard let gradient = CGGradient(colorsSpace: context.colorSpace, colors: parts, locations: nil) else { return }
        context.saveGState()
        context.clip(to: rect)
        context.drawLinearGradient(gradient, start: rect.origin, end: CGPoint(x: rect.maxX, y: rect.maxY), options: [])
        context.restoreGState()
    }

    /// A symbol of the system, so that there is something else than text beside it.
    func symbol(_ name: String, in rect: CGRect, _ color: UInt32) {
        let configuration = NSImage.SymbolConfiguration(pointSize: rect.height, weight: .medium)
            .applying(NSImage.SymbolConfiguration(paletteColors: [NSColor(cgColor: Self.color(color)) ?? .black]))
        guard let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(configuration) else { return }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
        let size = image.size, zoom = min(rect.width / size.width, rect.height / size.height)
        let place = CGRect(
            x: rect.midX - size.width * zoom / 2, y: rect.midY - size.height * zoom / 2, width: size.width * zoom, height: size.height * zoom)
        image.draw(in: place, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
        NSGraphicsContext.restoreGraphicsState()
    }

    /// Pixels here and there that are a little lighter or darker, always the same ones, as in a photo.
    func grain(_ count: Int) {
        var state: UInt32 = 7
        func random(_ limit: CGFloat) -> CGFloat {
            state = state &* 1_664_525 &+ 1_013_904_223
            return CGFloat(state >> 8).truncatingRemainder(dividingBy: limit * Self.scale) / Self.scale
        }
        for color in [0xFFFFFF, 0x000000] as [UInt32] {
            context.setFillColor(Self.color(color, alpha: 0.05))
            context.fill((0..<count / 2).map { _ in CGRect(x: random(size.width), y: random(size.height), width: 1, height: 1) })
        }
    }

    static func color(_ value: UInt32, alpha: CGFloat = 1) -> CGColor {
        CGColor(
            srgbRed: CGFloat(value >> 16 & 0xFF) / 255, green: CGFloat(value >> 8 & 0xFF) / 255, blue: CGFloat(value & 0xFF) / 255, alpha: alpha)
    }

    // MARK: Texts

    /// How a text looks. Lines are broken where `width` ends.
    struct Style {
        var size: CGFloat = 13
        var weight: NSFont.Weight = .regular
        var color: UInt32 = 0x1C1C1E
        var edge = Edge.leading
        var width: CGFloat?
        var lineHeight: CGFloat?
        var isCode = false
        var hasShadow = false
    }

    /// `place` is the line that the text stands on: where it begins, its middle or where it ends.
    func write(_ phrase: Phrase, at place: CGPoint, _ style: Style, in container: CGRect) {
        let language = way.source(phrases.count), text = phrase.text(in: language)
        phrases.append(phrase)
        draw(text, language, at: place, style, in: container, text == phrase.text(in: way.target) ? .either : .translated)
    }

    /// Something that is the same in every language. Returns where the next text on the same line may begin.
    @discardableResult
    func keep(_ text: String, at place: CGPoint, _ style: Style) -> CGFloat {
        draw(text, "en", at: place, style, in: whole, .kept)
        return place.x + CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(styled(text, "en", style)), nil, nil, nil))
    }

    /// How much room the next text takes, for a bubble around it.
    func size(of phrase: Phrase, _ style: Style) -> CGSize {
        let language = way.source(phrases.count), lines = lines(of: styled(phrase.text(in: language), language, style), width: style.width)
        return CGSize(width: lines.map(\.length).max() ?? 0, height: CGFloat(lines.count) * (style.lineHeight ?? 1.4 * style.size))
    }

    private func draw(_ text: String, _ language: String, at place: CGPoint, _ style: Style, in container: CGRect, _ fate: TranslationScene.Fate) {
        var boxes: [CGRect] = [], base = place.y
        for (line, length) in lines(of: styled(text, language, style), width: style.width) {
            let x = switch style.edge {
            case .leading: place.x
            case .center: place.x - length / 2
            case .trailing: place.x - length
            }
            if hasText { draw(line, x: x, base: base, hasShadow: style.hasShadow) }
            let box = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
            boxes.append(CGRect(x: x + box.minX, y: base - box.maxY, width: box.width, height: box.height).pixels(Self.scale))
            base += style.lineHeight ?? 1.4 * style.size
        }
        let middle = place.y - TextRuler(text, language: language, weight: style.weight, isCode: style.isCode).middle * style.size
        known.append(TranslationScene.Known(
            text: text, fate: fate, lines: boxes, middle: middle * Self.scale, size: style.size * Self.scale, color: style.color,
            isCentered: style.edge == .center, container: container.pixels(Self.scale)))
    }

    private func styled(_ text: String, _ language: String, _ style: Style) -> NSAttributedString {
        let font = style.isCode
            ? NSFont.monospacedSystemFont(ofSize: style.size, weight: style.weight) : NSFont.systemFont(ofSize: style.size, weight: style.weight)
        return NSAttributedString(string: text, attributes: [
            .font: font, NSAttributedString.Key(kCTForegroundColorAttributeName as String): Self.color(style.color),
            NSAttributedString.Key(kCTLanguageAttributeName as String): language,
        ])
    }

    private func lines(of text: NSAttributedString, width: CGFloat?) -> [(line: CTLine, length: CGFloat)] {
        let typesetter = CTTypesetterCreateWithAttributedString(text)
        var lines: [(line: CTLine, length: CGFloat)] = [], start = 0
        while start < text.length {
            let count = max(width.map { CTTypesetterSuggestLineBreak(typesetter, start, Double($0)) } ?? text.length, 1)
            let line = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: min(count, text.length - start)))
            lines.append((line, CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth(line))))
            start += count
        }
        return lines
    }

    private func draw(_ line: CTLine, x: CGFloat, base: CGFloat, hasShadow: Bool) {
        context.saveGState()
        if hasShadow { context.setShadow(offset: CGSize(width: 0, height: -2), blur: 6, color: Self.color(0, alpha: 0.6)) }
        context.translateBy(x: x, y: base)
        context.scaleBy(x: 1, y: -1)
        context.textMatrix = .identity
        context.textPosition = .zero
        CTLineDraw(line, context)
        context.restoreGState()
    }
}
