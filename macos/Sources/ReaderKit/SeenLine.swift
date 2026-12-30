import CoreGraphics
import Foundation
import Vision

/// A line of text the way Vision sees it. Places are in pixels of the region.
struct SeenLine: Sendable {
    let text: String
    let area: CGRect
    /// 0 to 1.
    let confidence: Double
    /// In degrees, away from the nearer edge of the page: 0 for a line across it, and for one that runs straight down as well.
    var slant = 0.0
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
    init?(_ observation: RecognizedTextObservation, in tile: Tile, proofreader: Proofreader? = nil) {
        let area = tile.place(observation.boundingBox)
        guard !area.isEmpty, let text = observation.topCandidates(1).first,
              !text.string.allSatisfy({ $0.isWhitespace })
        else { return nil }
        let line = SeenLine(
            text: text.string, area: area, confidence: Double(text.confidence), slant: Self.slant(of: observation, in: tile)
        ) { Self.words(of: text, area: area, in: tile) }
        let corrections = proofreader?.corrections(
            of: text.string, Proofreader.Unit.all(of: text, in: tile), in: tile.pixels(of: observation.boundingBox)) ?? []
        self = corrections.isEmpty ? line : line.corrected(corrections.map {
            .init(range: $0.range, character: $0.character, area: tile.place($0.area))
        })
    }

    /// The same line with all of these in it, which are in the order of the text.
    func corrected(_ corrections: [Proofreader.Correction]) -> SeenLine {
        var text = "", added: [SeenWord] = [], kept: [(range: Range<Int>, shift: Int)] = [], start = 0
        func keep(_ range: Range<Int>) {
            kept.append((range, text.utf16.count - range.lowerBound))
            text += self.text.part(range)
        }
        for correction in corrections {
            keep(start..<correction.range.lowerBound)
            start = correction.range.upperBound
            // Where the model has seen a space in place of a character, there is one next to Latin letters only.
            let isSpace = correction.range.isEmpty && text.last?.isWhitespace ?? false
            while isSpace, text.last?.isWhitespace ?? false { text.removeLast() }
            if isSpace, text.last?.isDense == false { text += " " }
            let character = String(correction.character), place = text.utf16.count
            added.append(SeenWord(range: place..<place + character.utf16.count, area: correction.area))
            text += character
            if isSpace, self.text.part(start..<self.text.utf16.count).first?.isDense == false { text += " " }
        }
        keep(start..<self.text.utf16.count)
        return SeenLine(text: text, area: area, confidence: confidence, slant: slant) { [words, added, kept] in
            let known = words().compactMap { word -> SeenWord? in
                guard let part = kept.first(where: { $0.range.contains(word.range.lowerBound) }) else { return nil }
                let range = word.range.lowerBound + part.shift..<word.range.upperBound + part.shift
                return SeenWord(range: range, area: added.reduce(word.area) { $0.without($1.area) })
            }
            return (known + added).sorted { $0.range.lowerBound < $1.range.lowerBound }
        }
    }

    private static func slant(of observation: RecognizedTextObservation, in tile: Tile) -> Double {
        let size = CGSize(width: tile.width, height: tile.height)
        let start = observation.topLeft.toImageCoordinates(size), end = observation.topRight.toImageCoordinates(size)
        let angle = abs(atan2(end.y - start.y, end.x - start.x)) * 180 / .pi, rest = angle.truncatingRemainder(dividingBy: 90)
        return Double(min(rest, 90 - rest))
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
    var isDense: Bool {
        unicodeScalars.contains { letter in
            switch letter.value {
            case 0x2E80...0xD7FF, 0xF900...0xFAFF, 0xFF00...0xFFEF, 0x20000...0x3FFFF: true
            default: false
            }
        }
    }
}

extension CGRect {
    /// What is left of a box on one side of another one that reaches into it.
    fileprivate func without(_ other: CGRect) -> CGRect {
        guard intersects(other) else { return self }
        return other.midX > midX
            ? CGRect(x: minX, y: minY, width: max(other.minX - minX, 0), height: height)
            : CGRect(x: other.maxX, y: minY, width: max(maxX - other.maxX, 0), height: height)
    }

    /// About where some letters of a line are, as if all of them had the same width.
    func part(_ letters: Range<Int>, of count: Int) -> CGRect {
        let start = CGFloat(letters.lowerBound) / CGFloat(count), share = CGFloat(letters.count) / CGFloat(count)
        return height > width
            ? CGRect(x: minX, y: minY + start * height, width: width, height: share * height)
            : CGRect(x: minX + start * width, y: minY, width: share * width, height: height)
    }
}

extension String {
    /// The part at a place that is counted in UTF-16 units.
    func part(_ range: Range<Int>) -> Substring {
        let start = Index(utf16Offset: range.lowerBound, in: self), end = Index(utf16Offset: range.upperBound, in: self)
        return self[start..<end]
    }
}
