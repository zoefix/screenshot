import CoreGraphics
import CoreText

/// Finds the best way to write a translation into the place of the original: as large as that was, and only if there is no other
/// way with less air between the lines, smaller, narrower or cut off.
public enum Typesetter {
    /// `largest` keeps the members of a family at the same size. `scale` is the number of pixels per point.
    public static func set(
        _ text: String, language: String, style: BlockStyle, place: BlockPlace, scale: CGFloat, largest: CGFloat = .infinity
    ) -> Typeset {
        // What cannot fit anyway only takes time.
        let most = 6 * capacity(of: place, language: language, style: style) + 200
        let shown = text.count > most ? String(text.prefix(most)) + "…" : text
        let setting = Setting(text: shown, language: language, style: style, place: place, scale: scale)
        guard place.isVertical else { return setting.typeset(largest: largest) }
        return ColumnSetter(setting: setting).typeset(largest: largest)
    }

    /// About how many characters fit at full size, so that a model can keep to it.
    public static func capacity(of place: BlockPlace, language: String, style: BlockStyle) -> Int {
        let isDense = LetteredText.isDense(language), letter = style.size * (isDense ? 1.02 : style.isMonospaced ? 0.61 : 0.51)
        guard !place.isVertical else { return max(1, Int(place.area.width * place.area.height / (letter * style.size * 1.4))) }
        let setting = Setting(text: "", language: language, style: style, place: place, scale: 2)
        let characters = setting.widths.map { width in
            let lines = setting.lineCount(size: style.size, distance: style.size * setting.spacings[0], bottom: width.bottom)
            // Lines hardly ever end where the room does.
            return width.value * CGFloat(lines) / letter * (lines > 1 ? 0.92 : 1)
        }
        return max(1, Int(characters.max() ?? 1))
    }

    /// The font may become smaller by this much, but no smaller than so many points.
    static func leastSize(for size: CGFloat) -> CGFloat { min(size, max(size * 0.8, 10)) }
}

/// A text, and everything that decides what it looks like.
struct Setting {
    /// Lines may be this wide, as long as they do not go further down.
    struct Width {
        let value: CGFloat
        let bottom: CGFloat
    }

    let text: String
    let language: String
    let style: BlockStyle
    let place: BlockPlace
    let scale: CGFloat
    let isDense: Bool
    private let rise: CGFloat

    init(text: String, language: String, style: BlockStyle, place: BlockPlace, scale: CGFloat) {
        self.text = text
        self.language = language
        self.style = style
        self.place = place
        self.scale = scale
        isDense = LetteredText.isDense(language)
        rise = Outline.rise(of: language)
    }

    func typeset(largest: CGFloat) -> Typeset {
        let least = Typesetter.leastSize(for: style.size), first = max(min(style.size, largest), least)
        if let typeset = fitting(from: first, to: least, isCondensed: false) { return typeset }
        // Narrow letters are still better than words that end in the middle.
        let canBeNarrow = !isDense && !style.isMonospaced
        if canBeNarrow, let typeset = fitting(from: max(min(first, 0.92 * style.size), least), to: least, isCondensed: true) { return typeset }
        return cut(size: least, isCondensed: canBeNarrow)
    }

    /// The largest one that fits. The size goes down in steps of half a point.
    private func fitting(from first: CGFloat, to least: CGFloat, isCondensed: Bool) -> Typeset? {
        var size = first
        while true {
            if let typeset = fit(size, isCondensed: isCondensed) { return typeset }
            guard size > least else { return nil }
            size = max(size - 0.5, least)
        }
    }

    private func fit(_ size: CGFloat, isCondensed: Bool) -> Typeset? {
        guard let breaker = breaker(size, isCondensed: isCondensed) else { return nil }
        // Titles and what stands in the middle look best when their lines are about as long as each other.
        let isEven = style.alignment == .center || (style.weight >= 550 && text.count <= 80)
        for spacing in spacings {
            let distance = snapped(size * spacing)
            for width in widths {
                let most = lineCount(size: size, distance: distance, bottom: width.bottom)
                guard let lines = breaker.pleasantLines(in: width.value, indent: style.indent, most: most, isEven: isEven) else { continue }
                return placed(lines, size: size, distance: distance, isTruncated: false)
            }
        }
        return nil
    }

    /// Leaves out what is too much, wherever there is the most room.
    private func cut(size: CGFloat, isCondensed: Bool) -> Typeset {
        let distance = snapped(size * spacings[spacings.count - 1])
        func room(_ width: Width) -> CGFloat { width.value * CGFloat(lineCount(size: size, distance: distance, bottom: width.bottom)) }
        guard let breaker = breaker(size, isCondensed: isCondensed), let width = widths.max(by: { room($0) < room($1) }) else {
            return placed([], size: size, distance: distance, isTruncated: true)
        }
        let dots = CTLineCreateWithAttributedString(
            LetteredText.make("…", language: language, style: style, size: size, isCondensed: isCondensed))
        let most = lineCount(size: size, distance: distance, bottom: width.bottom)
        let (lines, isTruncated) = breaker.cutLines(in: width.value, indent: style.indent, most: most, dots: dots)
        return placed(lines, size: size, distance: distance, isTruncated: isTruncated)
    }

    private func breaker(_ size: CGFloat, isCondensed: Bool) -> LineBreaker? {
        LineBreaker(LetteredText.make(text, language: language, style: style, size: size, isCondensed: isCondensed), size: size)
    }

    // MARK: Room

    /// A paragraph keeps the width it had and gets wider only when there are too many lines otherwise. A single line goes as far as
    /// it can before there is a second one.
    var widths: [Width] {
        let own = Width(value: min(place.area.width + 0.25 * style.size, place.room.width), bottom: place.depth)
        let all = Width(value: place.room.width, bottom: place.room.maxY)
        return style.lineHeight == nil ? [all, own] : [own, all]
    }

    /// How far the lines are from each other compared with the size of the font, the best distance first.
    var spacings: [CGFloat] {
        let usual: CGFloat = isDense ? 1.42 : 1.28, tightest: CGFloat = isDense ? 1.2 : 1.12
        guard let lineHeight = style.lineHeight else { return [usual, tightest] }
        // The original shows how much air the page has. Dense writing needs more of it than Latin letters.
        let own = max(lineHeight / style.size, tightest), airy = isDense && !style.isDense ? max(own, min(1.1 * own, 1.6)) : own
        return [airy, own, min(own, usual), tightest].reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
    }

    /// At least one, even if there is not enough room for it.
    func lineCount(size: CGFloat, distance: CGFloat, bottom: CGFloat) -> Int {
        let height = place.isCentered
            ? 2 * min(place.middle - place.room.minY, place.room.maxY - place.middle) - 1.05 * size
            : bottom - place.middle - 0.55 * size
        return max(1, Int((height / distance).rounded(.down)) + 1)
    }

    /// Lines stand on whole pixels, as everywhere on the screen.
    func snapped(_ length: CGFloat) -> CGFloat { max((length * scale).rounded(), 1) / scale }

    // MARK: Place

    private func placed(_ lines: [CTLine], size: CGFloat, distance: CGFloat, isTruncated: Bool) -> Typeset {
        let height = CGFloat(max(lines.count - 1, 0)) * distance
        let first = snapped((place.isCentered ? place.middle - height / 2 : place.middle) + rise * size)
        var placed: [(line: CTLine, origin: CGPoint)] = [], frame = CGRect.null, ink = CGRect.null
        for (index, line) in lines.enumerated() {
            var ascent: CGFloat = 0, descent: CGFloat = 0
            CTLineGetTypographicBounds(line, &ascent, &descent, nil)
            let width = LineBreaker.width(of: line), base = first + CGFloat(index) * distance
            var letters = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
            if letters.isNull || letters.isInfinite { letters = CGRect(x: 0, y: 0, width: width, height: 0) }
            // What begins at an edge begins where all texts begin there. Everywhere else it is the letters that people see.
            let x = switch style.alignment {
            case .leading: place.area.minX + (index == 0 ? style.indent : 0)
            case .center: place.area.midX - letters.midX
            case .trailing: place.area.maxX - letters.maxX
            }
            let left = min(max(x, place.room.minX), max(place.room.maxX - width, place.room.minX))
            placed.append((line, CGPoint(x: left, y: base)))
            frame = frame.union(CGRect(x: left, y: base - ascent, width: width, height: ascent + descent))
            ink = ink.union(CGRect(x: left + letters.minX, y: base - letters.maxY, width: letters.width, height: letters.height))
        }
        return Typeset(lines: placed, isVertical: false, frame: frame, ink: ink, size: size, isTruncated: isTruncated)
    }
}
