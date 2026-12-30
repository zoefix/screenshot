import CoreGraphics
import CoreVideo
import Vision

/// Looks again at the characters that the models of macOS lose or take for others. With the usual fonts they leave out
/// every other 的, the most common character of all in Chinese, whatever they are asked for. A screen has been drawn with
/// fonts that are at hand, so the shape of what is there decides.
struct Proofreader {
    /// A character for a place in a line.
    struct Correction: Equatable {
        /// What it takes the place of, in UTF-16 units. Empty when it was lost.
        let range: Range<Int>
        let character: Character
        let area: CGRect
    }

    /// A character of a dense writing, or a word with Latin letters. Places are in pixels of the picture.
    struct Unit {
        let isDense: Bool
        /// In UTF-16 units of the line.
        let range: Range<Int>
        let box: CGRect
        /// Where the last letter begins. Its box reaches to the next one that the model has found.
        let lastLetter: CGFloat

        /// From where on there can be another character, and how much room there has to be from there. Letters are of
        /// different widths, but none of them looks like a character.
        fileprivate func rest(_ em: CGFloat) -> (start: CGFloat, least: CGFloat) {
            isDense ? (lastLetter + 0.6 * em, 0.9 * em) : (lastLetter, 1.25 * em)
        }
    }

    /// Those that are lost, and how much a gap has to look like them. Others reach 0.7 for 的, apart from three that share
    /// half of it.
    private static let lost: KeyValuePairs<Character, Float> = ["的": 0.72, "窗": 0.8, "箱": 0.8, "鼠": 0.8]

    /// What a character may be in truth. The shapes of these are different enough.
    private static let doubles: [Character: Character] = [
        "旳": "的", "昀": "的", "钓": "的", "约": "的", "齒": "窗", "歯": "窗", "齿": "窗", "菌": "窗", "蓾": "窗",
        "頻": "類", "纇": "類", "顃": "類", "顆": "顯", "没": "沒", "装": "裝", "様": "樣", "歴": "歷", "録": "錄", "覧": "覽",
        "顔": "顏", "処": "處", "内": "內", "査": "查", "貢": "頁", "画": "面", "通": "適", "接": "按", "曾": "會", "薄": "簿",
        "后": "启", "井": "并", "換": "换", "裝": "装",
    ]

    /// How much more a place has to look like the other one than like the one that was read. Where that was right, it is
    /// never more than 0.09.
    private static let lead: Float = 0.1

    private let picture: CGImage

    /// The picture has to stay locked for as long as this lives.
    init?(_ buffer: CVPixelBuffer) {
        let stride = CVPixelBufferGetBytesPerRow(buffer), height = CVPixelBufferGetHeight(buffer)
        guard let bytes = CVPixelBufferGetBaseAddress(buffer),
              let pixels = CGDataProvider(dataInfo: nil, data: bytes, size: stride * height, releaseData: { _, _, _ in }),
              let picture = CGImage(
                width: CVPixelBufferGetWidth(buffer), height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: stride, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
                provider: pixels, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        self.picture = picture
    }

    /// From the beginning of the line to its end. `area` is that of the line, in pixels of the picture.
    func corrections(of text: String, _ units: [Unit], in area: CGRect) -> [Correction] {
        guard area.width > area.height, let first = units.first else { return [] }
        let widths = units.filter(\.isDense).map(\.box.width).sorted()
        // The wide boxes are those in front of a gap.
        let pitch = widths.count > 2 ? widths[widths.count / 3] : nil
        let sizes = pitch.map { width in [0.96, 1, 1.05].map { $0 * width } } ?? [1.5, 1.4, 1.3, 1.22, 1.15].map { area.height / $0 }
        let em = pitch ?? area.height / 1.3
        func place(_ start: CGFloat, _ end: CGFloat) -> CGRect {
            CGRect(x: start, y: area.minY, width: end - start, height: area.height).insetBy(dx: -em / 8, dy: -em / 8)
        }

        var corrections: [Correction] = []
        func fill(from start: CGFloat, to end: CGFloat, at index: Int) {
            let found = zip(matches(for: Self.lost.map(\.key), in: place(start, end), sizes: sizes), Self.lost)
                .filter { $0.likeness > $1.value }.map(\.0).max { $0.likeness < $1.likeness }
            guard let found else { return }
            corrections.append(Correction(range: index..<index, character: found.character, area: found.area))
        }
        if first.box.minX - area.minX > 0.7 * em { fill(from: area.minX, to: first.box.minX, at: first.range.lowerBound) }
        for (number, unit) in units.enumerated() {
            let next = units.dropFirst(number + 1).first, end = next?.box.minX ?? area.maxX
            if unit.isDense, let read = text.part(unit.range).first, let other = Self.doubles[read] {
                let both = matches(for: [read, other], in: place(unit.box.minX, min(unit.box.minX + 1.1 * em, end)), sizes: sizes)
                if both.count == 2, both[1].likeness > both[0].likeness + Self.lead {
                    corrections.append(Correction(range: unit.range, character: other, area: both[1].area))
                }
            }
            let rest = unit.rest(em)
            if end - rest.start > rest.least { fill(from: rest.start, to: end, at: next?.range.lowerBound ?? unit.range.upperBound) }
        }
        return corrections
    }

    private struct Match {
        let character: Character
        let shapes: [Shape]
        var likeness: Float = 0
        var area = CGRect.null
    }

    /// Where each of the characters is most likely to be in a part of the picture, and how likely that is.
    private func matches(for characters: [Character], in place: CGRect, sizes: [CGFloat]) -> [Match] {
        let place = place.intersection(CGRect(x: 0, y: 0, width: picture.width, height: picture.height)).integral
        guard !place.isEmpty, let part = picture.cropping(to: place) else { return [] }
        var matches = characters.map { Match(character: $0, shapes: Shape.shapes(of: $0)) }
        for size in sizes {
            let zoom = CGFloat(Shape.side) / size
            let width = Int((place.width * zoom).rounded()), height = Int((place.height * zoom).rounded())
            guard width >= Shape.side, height >= Shape.side, let ink = Shape.ink(width: width, height: height, { context in
                context.interpolationQuality = .high
                context.draw(part, in: CGRect(x: 0, y: 0, width: width, height: height))
            }) else { continue }
            for y in 0...height - Shape.side {
                for x in 0...width - Shape.side {
                    guard let shape = Shape(ink, x: x, y: y, width: width) else { continue }
                    for index in matches.indices {
                        let likeness = matches[index].shapes.map(shape.likeness).max() ?? 0
                        guard likeness > matches[index].likeness else { continue }
                        matches[index].likeness = likeness
                        matches[index].area = CGRect(
                            x: place.minX + CGFloat(x) / zoom, y: place.minY + CGFloat(y) / zoom, width: size, height: size)
                    }
                }
            }
        }
        return matches
    }
}

extension Proofreader.Unit {
    static func all(of text: RecognizedText, in tile: Tile) -> [Proofreader.Unit] {
        let string = text.string
        func box(_ range: Range<String.Index>) -> CGRect? { text.boundingBox(for: range).map { tile.pixels(of: $0.boundingBox) } }
        var units: [Proofreader.Unit] = [], start = string.startIndex
        while start < string.endIndex {
            guard !string[start].isWhitespace else {
                start = string.index(after: start)
                continue
            }
            let isDense = string[start].isDense
            let end = isDense
                ? string.index(after: start)
                : string[start...].firstIndex { $0.isDense || $0.isWhitespace } ?? string.endIndex
            let last = string.index(before: end)
            if let whole = box(start..<end), let letter = last == start ? whole : box(last..<end) {
                let range = start.utf16Offset(in: string)..<end.utf16Offset(in: string)
                units.append(Proofreader.Unit(isDense: isDense, range: range, box: whole, lastLetter: letter.minX))
            }
            start = end
        }
        return units
    }
}
