import CoreGraphics
import Vision

/// A line of text the way Vision sees it. Places are in pixels of the region.
struct SeenLine: Sendable {
    let text: String
    let area: CGRect
    /// 0 to 1.
    let confidence: Double
    /// From the first word to the last. Finding their places takes a moment, so only a few lines are asked for them.
    let words: @Sendable () -> [SeenWord]
}

/// A word, or as little of a text without spaces as there is a place for.
struct SeenWord: Equatable, Sendable {
    /// In UTF-16 units of the line.
    let range: Range<Int>
    let area: CGRect
}

extension SeenLine {
    /// Nil when there is nothing to read in it.
    init?(_ observation: RecognizedTextObservation, in tile: Tile) {
        let area = tile.place(observation.boundingBox)
        guard !area.isEmpty, let text = observation.topCandidates(1).first,
              !text.string.allSatisfy({ $0.isWhitespace })
        else { return nil }
        self.init(text: text.string, area: area, confidence: Double(text.confidence)) {
            Self.words(of: text, area: area, in: tile)
        }
    }

    private static func words(of text: RecognizedText, area: CGRect, in tile: Tile) -> [SeenWord] {
        let string = text.string
        var words: [SeenWord] = []
        for token in string.split(whereSeparator: \.isWhitespace) {
            let isDense = token.contains(where: \.isDense), first = words.count
            var start = token.startIndex
            while start < token.endIndex {
                let end = isDense ? token.index(after: start) : token.endIndex
                let range = start.utf16Offset(in: string)..<end.utf16Offset(in: string)
                let box = text.boundingBox(for: start..<end).map { tile.place($0.boundingBox) }
                let place = box ?? area.part(range, of: string.utf16.count)
                // Letters of the same word share one box.
                if words.count > first, let last = words.last, last.area == place {
                    words[words.count - 1] = SeenWord(range: last.range.lowerBound..<range.upperBound, area: place)
                } else {
                    words.append(SeenWord(range: range, area: place))
                }
                start = end
            }
        }
        return words
    }
}

extension Character {
    /// Whether it belongs to Chinese, Japanese or Korean, where Vision knows the places of single characters.
    fileprivate var isDense: Bool {
        unicodeScalars.contains { letter in
            switch letter.value {
            case 0x2E80...0xD7FF, 0xF900...0xFAFF, 0xFF00...0xFFEF, 0x20000...0x3FFFF: true
            default: false
            }
        }
    }
}

extension CGRect {
    /// About where some letters of a line are, as if all of them had the same width.
    fileprivate func part(_ letters: Range<Int>, of count: Int) -> CGRect {
        let start = CGFloat(letters.lowerBound) / CGFloat(count), share = CGFloat(letters.count) / CGFloat(count)
        return height > width
            ? CGRect(x: minX, y: minY + start * height, width: width, height: share * height)
            : CGRect(x: minX + start * width, y: minY, width: share * width, height: height)
    }
}
