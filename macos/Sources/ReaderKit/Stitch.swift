import CoreGraphics

/// Two halves of a line that goes on from one tile to the next. Both tiles have seen what is in the overlap, but each
/// of them has cut the letters at its edge.
struct Stitch: Sendable {
    private let first: SeenLine
    private let second: SeenLine
    private let way: Direction

    /// Nil unless the second line goes on where the edge of the first tile has cut the first one.
    init?(_ first: SeenLine, in firstTile: CGRect, _ second: SeenLine, in secondTile: CGRect, _ way: Direction) {
        let (head, tail) = (first.area, second.area), whole = head.union(tail)
        let breadths = [way.breadth(of: head), way.breadth(of: tail)].sorted(), breadth = breadths[1]
        let isLevel = way.common(head, tail) >= breadths[0] / 2 && breadth <= 2.5 * breadths[0]
        let isNear = way.start(of: tail) - way.end(of: head) <= breadth / 2
        let isAlongTheWay = way.end(of: whole) - way.start(of: whole) >= 1.5 * way.breadth(of: whole)
        guard isLevel, isNear, isAlongTheWay else { return nil }

        // Each half has to lack what the other one has, or at least to touch the edge that may have cut a letter.
        let roomBehind = way.end(of: firstTile) - way.end(of: head)
        let roomBefore = way.start(of: tail) - way.start(of: secondTile)
        guard Self.lacks(way.end(of: tail) - way.end(of: head), room: roomBehind, breadth: breadth),
              Self.lacks(way.start(of: tail) - way.start(of: head), room: roomBefore, breadth: breadth)
        else { return nil }
        self.first = first
        self.second = second
        self.way = way
    }

    /// Whether the edge of a tile has cut a line, from what the other half has more than it on this side.
    private static func lacks(_ length: CGFloat, room: CGFloat, breadth: CGFloat) -> Bool {
        if length > breadth / 4 { return room <= 1.5 * breadth }
        return length > -breadth / 4 && room < breadth / 2
    }

    /// How well the halves are on the same level.
    var common: CGFloat { way.common(first.area, second.area) }

    /// Takes each word from the half that has seen more of it, and puts the letters together of one that both have cut.
    var line: SeenLine {
        let middle = (way.end(of: first.area) + way.start(of: second.area)) / 2
        let before = first.words(), after = second.words()
        var head = before.prefix(while: { way.middle(of: $0.area) < middle })
        let tail = after.drop(while: { way.middle(of: $0.area) < middle })
        // Errors of measuring can put the same word on the wrong side of the middle in both halves.
        if let left = before.dropFirst(head.count).first, let right = after.dropLast(tail.count).last,
           left.area.isMostlyShared(with: right.area) {
            head = before.prefix(head.count + 1)
        }
        guard let last = head.last else { return second }
        guard let next = tail.first else { return first }

        var text = String(first.text.part(0..<last.range.lowerBound)), words = Array(head.dropLast())
        let rest: Int
        let (ending, beginning) = (first.text.part(last.range), second.text.part(next.range))
        if let word = Self.united(ending, beginning, overlap: overlap(last, next)) {
            words.append(SeenWord(
                range: text.utf16.count..<text.utf16.count + word.utf16.count, area: last.area.union(next.area)))
            text += word
            rest = next.range.upperBound
        } else {
            words.append(last)
            text += first.text.part(last.range)
            if isSpace(between: last, and: next) { text += " " }
            rest = next.range.lowerBound
        }
        let shift = text.utf16.count - rest
        for word in tail where word.range.lowerBound >= rest {
            let range = word.range.lowerBound + shift..<word.range.upperBound + shift
            words.append(SeenWord(range: range, area: word.area))
        }
        text += second.text.part(rest..<second.text.utf16.count)
        let confidence = min(first.confidence, second.confidence)
        return SeenLine(text: text, area: first.area.union(second.area), confidence: confidence) { [words] in words }
    }

    /// How many letters of a word reach into the next one.
    private func overlap(_ word: SeenWord, _ next: SeenWord) -> Int {
        let letters = first.text.part(word.range).count
        let width = (way.end(of: word.area) - way.start(of: word.area)) / CGFloat(max(letters, 1))
        return Int(((way.end(of: word.area) - way.start(of: next.area)) / max(width, 1)).rounded())
    }

    /// One word out of the two parts of it, or nil when they are different ones. The letters next to the edges have
    /// often been taken for others, so the places have a say in how many both parts have in common, and of those the
    /// first half comes from the first part.
    private static func united(_ word: Substring, _ next: Substring, overlap: Int) -> String? {
        guard overlap > 0 else { return nil }
        let most = min(word.count, next.count, overlap + 2), least = min(max(overlap - 2, 1), most)
        func score(_ count: Int) -> Int {
            let same = zip(word.suffix(count), next.prefix(count)).filter { $0 == $1 }
            return 3 * same.count - abs(count - overlap)
        }
        guard let common = (least...most).max(by: { score($0) < score($1) }) else { return nil }
        let kept = (common + 1) / 2
        return String(word.dropLast(common - kept)) + String(next.dropFirst(kept))
    }

    private func isSpace(between word: SeenWord, and next: SeenWord) -> Bool {
        if word.range.upperBound < first.text.utf16.count {
            return first.text.part(word.range.upperBound..<word.range.upperBound + 1).first?.isWhitespace ?? false
        }
        if next.range.lowerBound > 0 {
            return second.text.part(next.range.lowerBound - 1..<next.range.lowerBound).first?.isWhitespace ?? false
        }
        return way.start(of: next.area) - way.end(of: word.area) > way.breadth(of: word.area) * 0.15
    }
}

extension String {
    /// The part at a place that is counted in UTF-16 units.
    fileprivate func part(_ range: Range<Int>) -> Substring {
        let start = Index(utf16Offset: range.lowerBound, in: self), end = Index(utf16Offset: range.upperBound, in: self)
        return self[start..<end]
    }
}
