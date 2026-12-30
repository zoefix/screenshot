import CoreGraphics

/// One line out of two readings of it. Vision has a model for each kind of writing, and reads a whole line with one of
/// them. The one for Latin letters makes nonsense of the Chinese words in an English sentence, and the one for Chinese
/// mixes up letters and digits that look alike. So each of them counts for what it knows.
struct SecondLook {
    /// A character that can be seen, and where it is in the text of its reading.
    private struct Letter {
        let character: Character
        let shape: Character
        let range: Range<Int>
        let isAfterSpace: Bool

        var isDense: Bool { character.isDense }
    }

    /// A stretch of the new line, taken from one of the two readings.
    private struct Piece {
        let isDense: Bool
        let letters: Range<Int>
    }

    /// The reading that knows Latin letters.
    private let latin: SeenLine
    /// The reading that knows Chinese, Japanese or Korean.
    private let dense: SeenLine
    private let latinLetters: [Letter]
    private let denseLetters: [Letter]

    /// Nil when there is nothing in the line that only the second reading knows.
    init?(latin: SeenLine, dense: SeenLine) {
        denseLetters = Self.letters(of: dense.text)
        // Some signs look like a character: the one for the Shift key like 个, a brace like 子.
        guard denseLetters.contains(where: { $0.isDense && !$0.character.looksLikeSign }) else { return nil }
        latinLetters = Self.letters(of: latin.text)
        self.latin = latin
        self.dense = dense
    }

    var line: SeenLine {
        var text = "", words: [SeenWord] = []
        let (latinWords, denseWords) = (latin.words(), dense.words())
        for (piece, isAfterSpace) in pieces {
            let letters = piece.isDense ? denseLetters : latinLetters, source = piece.isDense ? dense : latin
            let range = letters[piece.letters.lowerBound].range.lowerBound..<letters[piece.letters.upperBound - 1].range.upperBound
            if isAfterSpace, !text.isEmpty { text += " " }
            let shift = text.utf16.count - range.lowerBound
            for word in piece.isDense ? denseWords : latinWords where word.range.overlaps(range) {
                let part = word.range.clamped(to: range)
                let within = part.lowerBound - word.range.lowerBound..<part.upperBound - word.range.lowerBound
                words.append(SeenWord(
                    range: part.lowerBound + shift..<part.upperBound + shift,
                    area: part == word.range ? word.area : word.area.part(within, of: word.range.count)))
            }
            text += source.text.part(range)
        }
        let confidence = min(latin.confidence, dense.confidence)
        return SeenLine(text: text, area: latin.area.union(dense.area), confidence: confidence, slant: latin.slant) { [words] in words }
    }

    /// From the beginning of the line to its end, each with whether there is a space in front of it.
    private var pieces: [(piece: Piece, isAfterSpace: Bool)] {
        var result: [(piece: Piece, isAfterSpace: Bool)] = [], (nextLatin, nextDense) = (0, 0)
        func add(_ isDense: Bool, _ letters: Range<Int>, isAfterSpace: Bool) {
            guard !letters.isEmpty else { return }
            if let last = result.last?.piece, last.isDense == isDense, last.letters.upperBound == letters.lowerBound {
                result[result.count - 1].piece = Piece(isDense: isDense, letters: last.letters.lowerBound..<letters.upperBound)
            } else {
                result.append((Piece(isDense: isDense, letters: letters), isAfterSpace))
            }
        }
        /// Whether one of the readings has a space where the line goes on.
        func isSpace() -> Bool {
            latinLetters.indices.contains(nextLatin) && latinLetters[nextLatin].isAfterSpace
                || denseLetters.indices.contains(nextDense) && denseLetters[nextDense].isAfterSpace
        }
        for (latin, dense) in common + [(latinLetters.count, denseLetters.count)] {
            let (unknown, other) = (nextLatin..<latin, nextDense..<dense)
            if denseLetters[other].contains(where: \.isDense) {
                add(true, other, isAfterSpace: isSpace())
            } else {
                add(false, unknown, isAfterSpace: isSpace())
            }
            (nextLatin, nextDense) = (latin, dense)
            guard latinLetters.indices.contains(latin) else { break }
            // Signs between Chinese characters are as wide as those.
            let isWide = denseLetters[dense].isDense && isNextToDense(dense)
            add(isWide, isWide ? dense..<dense + 1 : latin..<latin + 1, isAfterSpace: isSpace())
            (nextLatin, nextDense) = (latin + 1, dense + 1)
        }
        return result
    }

    private func isNextToDense(_ index: Int) -> Bool {
        let before = index > 0 && !denseLetters[index].isAfterSpace && denseLetters[index - 1].isDense
        let after = index + 1 < denseLetters.count && !denseLetters[index + 1].isAfterSpace && denseLetters[index + 1].isDense
        return before || after
    }

    /// The letters on which both readings agree, as many as possible and rather in a row than on their own.
    private var common: [(latin: Int, dense: Int)] {
        let (rows, columns) = (latinLetters.count, denseLetters.count)
        var best = [[Int]](repeating: [Int](repeating: 0, count: columns + 1), count: rows + 1)
        var row = best
        for i in stride(from: rows - 1, through: 0, by: -1) {
            for j in stride(from: columns - 1, through: 0, by: -1) {
                if latinLetters[i].shape == denseLetters[j].shape {
                    row[i][j] = 2 + max(best[i + 1][j + 1], row[i + 1][j + 1] > 0 ? row[i + 1][j + 1] + 1 : 0)
                }
                best[i][j] = max(best[i + 1][j], best[i][j + 1], row[i][j])
            }
        }
        var result: [(latin: Int, dense: Int)] = [], (i, j) = (0, 0)
        while i < rows, j < columns, best[i][j] > 0 {
            if row[i][j] == best[i][j] {
                // Goes on with the row for as long as that is what has made it the best.
                repeat {
                    result.append((i, j))
                    (i, j) = (i + 1, j + 1)
                } while i < rows && j < columns && row[i][j] > 0 && row[i][j] + 1 >= best[i][j]
            } else if best[i + 1][j] == best[i][j] {
                i += 1
            } else {
                j += 1
            }
        }
        return result
    }

    private static func letters(of text: String) -> [Letter] {
        var letters: [Letter] = [], start = 0, isAfterSpace = false
        for character in text {
            let range = start..<start + character.utf16.count
            start = range.upperBound
            if !character.isWhitespace {
                letters.append(Letter(character: character, shape: character.shape, range: range, isAfterSpace: isAfterSpace))
            }
            isAfterSpace = character.isWhitespace
        }
        return letters
    }
}

extension Character {
    /// The same for those that a model mixes up, or that it writes in a way of its own.
    fileprivate var shape: Character {
        var plain = self
        if let value = unicodeScalars.first?.value, (0xFF01...0xFF5E).contains(value), let narrow = Unicode.Scalar(value - 0xFEE0) {
            plain = Character(narrow)
        }
        switch plain {
        case "I", "l", "i", "1", "|", "!": return "l"
        case "O", "o", "0": return "o"
        case "’", "‘", "`": return "'"
        case "“", "”", "„": return "\""
        case "–", "—": return "-"
        case "。": return "."
        case "、": return ","
        default: return plain.lowercased().first ?? plain
        }
    }

    /// Whether the models for Chinese take a sign for it, such as an arrow, a dash or a bracket.
    fileprivate var looksLikeSign: Bool {
        "个一二三丁卜十口日工人入八子了名〇・ーニハノトドロエ「」『』【】《》〈〉、。".contains(self) || (0xFF01...0xFF5E).contains(unicodeScalars.first?.value ?? 0)
    }
}
