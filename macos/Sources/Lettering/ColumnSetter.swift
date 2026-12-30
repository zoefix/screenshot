import CoreGraphics
import CoreText

/// Writes a translation from top to bottom, in columns from right to left, because the original was written so.
struct ColumnSetter {
    let setting: Setting

    private var place: BlockPlace { setting.place }

    func typeset(largest: CGFloat) -> Typeset {
        if let upright { return upright }
        let least = Typesetter.leastSize(for: setting.style.size)
        var size = max(min(setting.style.size, largest), least)
        while size > least {
            if let typeset = columns(size, isLast: false) { return typeset }
            size = max(size - 0.5, least)
        }
        return columns(least, isLast: true) ?? placed([], size: least, distance: least, isTruncated: true)
    }

    /// Latin words would have to lie on their side. If all of the columns together are wide enough, they need not.
    private var upright: Typeset? {
        guard !setting.isDense else { return nil }
        let area = place.area
        var style = setting.style
        style.alignment = .leading
        let flat = BlockPlace(area: area, room: area, depth: area.maxY, middle: area.minY + 0.6 * style.size)
        let typeset = Setting(text: setting.text, language: setting.language, style: style, place: flat, scale: setting.scale)
            .typeset(largest: .infinity)
        return typeset.isTruncated ? nil : typeset
    }

    private func columns(_ size: CGFloat, isLast: Bool) -> Typeset? {
        let text = LetteredText.make(
            setting.text, language: setting.language, style: setting.style, size: size, isVertical: setting.isDense)
        guard let breaker = LineBreaker(text, size: size) else { return nil }
        let distance = setting.snapped(size * max((setting.style.lineHeight ?? 1.5 * setting.style.size) / setting.style.size, 1.3))
        let most = max(1, Int(((place.middle - 0.55 * size - place.room.minX) / distance).rounded(.down)) + 1)
        for length in [place.area.height + 0.25 * size, place.room.maxY - place.area.minY] {
            guard let lines = breaker.pleasantLines(in: length, indent: 0, most: most, isEven: false) else { continue }
            return placed(lines, size: size, distance: distance, isTruncated: false)
        }
        guard isLast else { return nil }
        let dots = CTLineCreateWithAttributedString(LetteredText.make("…", language: setting.language, style: setting.style, size: size))
        let (lines, isTruncated) = breaker.cutLines(in: place.room.maxY - place.area.minY, indent: 0, most: most, dots: dots)
        return placed(lines, size: size, distance: distance, isTruncated: isTruncated)
    }

    private func placed(_ lines: [CTLine], size: CGFloat, distance: CGFloat, isTruncated: Bool) -> Typeset {
        let rise = setting.isDense ? Self.rise(of: setting.language) : Outline.rise(of: setting.language), top = place.area.minY - 0.05 * size
        var placed: [(line: CTLine, origin: CGPoint)] = [], frame = CGRect.null
        for (index, line) in lines.enumerated() {
            let middle = place.middle - CGFloat(index) * distance
            placed.append((line, CGPoint(x: middle - rise * size, y: top)))
            frame = frame.union(CGRect(x: middle - size / 2, y: top, width: size, height: LineBreaker.width(of: line)))
        }
        let ink = frame.isNull ? frame : frame.insetBy(dx: -0.15 * size, dy: -0.15 * size)
        return Typeset(lines: placed, isVertical: true, frame: frame, ink: ink, size: size, isTruncated: isTruncated)
    }

    /// How far the middle of an upright character is above the line it stands on, compared with the size of the font. Core Text lets
    /// that line run through the middle of a column, more or less, so what it draws is measured.
    private static func rise(of language: String) -> CGFloat {
        let side = 120, size: CGFloat = 60
        let line = CTLineCreateWithAttributedString(
            LetteredText.make("国", language: language, style: BlockStyle(size: size, color: 0xFFFFFF), size: size, isVertical: true))
        var pixels = [UInt8](repeating: 0, count: side * side)
        pixels.withUnsafeMutableBytes { (bytes: UnsafeMutableRawBufferPointer) in
            guard let context = CGContext(
                data: bytes.baseAddress, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side,
                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return }
            context.textPosition = CGPoint(x: size / 2, y: size)
            CTLineDraw(line, context)
            context.flush()
        }
        let rows = (0..<side).filter { row in pixels[row * side..<(row + 1) * side].contains { $0 > 128 } }
        guard let first = rows.first, let last = rows.last else { return 0 }
        // The first row is the highest one.
        return (CGFloat(side) - CGFloat(first + last + 1) / 2 - size) / size
    }
}
