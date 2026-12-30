import CoreGraphics
import CoreText
import Foundation

/// Breaks a text into lines.
struct LineBreaker {
    private let typesetter: CTTypesetter
    private let text: NSString
    private let size: CGFloat

    /// Nil when Core Text refuses, because the text would take more work than any real one.
    init?(_ text: NSAttributedString, size: CGFloat) {
        guard let typesetter = CTTypesetterCreateWithAttributedStringAndOptions(text, nil) else { return nil }
        self.typesetter = typesetter
        self.text = text.string as NSString
        self.size = size
    }

    static func width(of line: CTLine) -> CGFloat {
        CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth(line))
    }

    /// Nil when there would be more than `most` lines, or when a word does not fit into one.
    func lines(in width: CGFloat, indent: CGFloat, most: Int) -> [CTLine]? {
        var lines: [CTLine] = [], start = 0
        while start < text.length {
            let room = lines.isEmpty ? width - indent : width
            guard lines.count < most, room > 0 else { return nil }
            let end = nextBreak(after: start, in: room)
            guard end == text.length || !isInsideOfWord(end) else { return nil }
            let line = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: end - start))
            guard Self.width(of: line) <= room + 0.5 else { return nil }
            lines.append(line)
            start = end
        }
        return lines
    }

    /// The same, but without a last line that has hardly anything in it. When the text is even, all lines have about the same length.
    func pleasantLines(in width: CGFloat, indent: CGFloat, most: Int, isEven: Bool) -> [CTLine]? {
        guard let first = lines(in: width, indent: indent, most: most) else { return nil }
        guard first.count > 1, let last = first.last, text.rangeOfCharacter(from: .newlines).location == NSNotFound else { return first }
        if isEven {
            var best = first, (low, high) = (width / 3, width)
            for _ in 0..<8 {
                let middle = (low + high) / 2
                if let narrower = lines(in: middle, indent: indent, most: first.count) { (best, high) = (narrower, middle) } else { low = middle }
            }
            return best
        }
        let least = 2.4 * size, shares: [CGFloat] = [0.97, 0.94, 0.91, 0.88]
        guard Self.width(of: last) < least else { return first }
        for share in shares {
            if let narrower = lines(in: width * share, indent: indent, most: first.count), let last = narrower.last, Self.width(of: last) >= least {
                return narrower
            }
        }
        return first
    }

    /// As many lines as there may be, the last one with three dots in place of what is too much. A word that is too long for a line
    /// ends in these dots as well, and with it the text.
    func cutLines(in width: CGFloat, indent: CGFloat, most: Int, dots: CTLine) -> (lines: [CTLine], isTruncated: Bool) {
        var lines: [CTLine] = [], start = 0, isTruncated = false
        while start < text.length, lines.count < most {
            let room = max(lines.isEmpty ? width - indent : width, 1), next = nextBreak(after: start, in: room)
            let isLast = lines.count == most - 1 || next < text.length && isInsideOfWord(next), end = isLast ? text.length : next
            let line = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: end - start))
            if Self.width(of: line) > room + 0.5 {
                lines.append(CTLineCreateTruncatedLine(line, Double(room), .end, dots) ?? dots)
                isTruncated = true
            } else {
                lines.append(line)
            }
            start = end
        }
        return (lines, isTruncated)
    }

    private func nextBreak(after start: Int, in width: CGFloat) -> Int {
        min(start + max(CTTypesetterSuggestLineBreak(typesetter, start, Double(width)), 1), text.length)
    }

    /// Whether a break there would tear a word apart that has spaces around it. Between the characters of other scripts it is fine.
    private func isInsideOfWord(_ place: Int) -> Bool {
        func isSpaced(_ unit: unichar) -> Bool {
            guard unit < 0x0E00 || (0x1E00..<0x2000).contains(unit), let letter = Unicode.Scalar(unit) else { return false }
            return letter.properties.isAlphabetic
        }
        return isSpaced(text.character(at: place - 1)) && isSpaced(text.character(at: place))
    }
}
