/// Several lines as one text, with the way back from a place in it to the lines.
struct Transcript {
    /// A part of a line, in UTF-16 units.
    struct Part: Equatable {
        let line: Int
        let range: Range<Int>
    }

    private(set) var text = ""
    private var parts: [Part] = []
    private var length = 0

    /// `line` is the number that places lead back to.
    mutating func append(_ words: String, line: Int, after separator: String) {
        let start = parts.isEmpty ? 0 : length + separator.utf16.count
        text += parts.isEmpty ? words : separator + words
        length = start + words.utf16.count
        parts.append(Part(line: line, range: start..<length))
    }

    /// What the lines have in common with a place in the text.
    func parts(of place: Range<Int>) -> [Part] {
        parts.compactMap { part -> Part? in
            let common = part.range.clamped(to: place), start = part.range.lowerBound
            guard !common.isEmpty else { return nil }
            return Part(line: part.line, range: common.lowerBound - start..<common.upperBound - start)
        }
    }
}
