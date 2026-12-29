import CoreGraphics
import ScreenshotCore
import ScreenshotKit

/// Finds what should not leave this Mac by accident, and where it is.
enum SecretFinder {
    private struct Find {
        let kind: SecretKind
        let parts: [Transcript.Part]

        func covers(_ other: Find) -> Bool {
            other.parts.allSatisfy { part in
                parts.contains { $0.line == part.line && part.range.clamped(to: $0.range) == part.range }
            }
        }
    }

    /// How many points an area reaches beyond the words.
    private static let points = 2.0

    /// `blocks` are what the lines have been arranged to. `bounds` is the region, in its own pixels.
    static func secrets(
        in lines: [SeenLine], blocks: [ArrangedBlock], scale: Double, bounds: CGRect
    ) -> [FoundSecret] {
        var found: [Find] = []
        func add(_ finds: [Find]) {
            for find in finds where !found.contains(where: { $0.covers(find) }) {
                found.removeAll { find.covers($0) }
                found.append(find)
            }
        }
        // What is side by side can be the groups of a number, but just as well a label and its value.
        let order = blocks.flatMap(\.lines).map(Int.init)
        add(finds(in: transcript(of: order, in: lines) { previous, next in
            2 * Direction.right.common(previous, next) > min(previous.height, next.height) ? " " : "\n"
        }))
        add(finds(in: transcript(of: order, in: lines) { _, _ in "\n" }))
        // The lines of a listing are separate ones, while those of a paragraph go on wherever the page was too narrow.
        for block in blocks where block.lines.count > 1 && !block.text.contains("\n") {
            add(broken(in: block.lines.map(Int.init), of: lines, known: found))
        }
        let margin = CGFloat(points * scale)
        return found.map { find -> FoundSecret in
            let areas = find.parts.map { part -> CGRect in
                let words = area(of: part.range, in: lines[part.line])
                return words.insetBy(dx: -margin, dy: -margin).integral.intersection(bounds)
            }
            return FoundSecret(kind: FoundSecret.Kind(find.kind), areas: areas)
        }
    }

    private static func finds(in transcript: Transcript) -> [Find] {
        findSecrets(text: transcript.text).map { span in
            Find(kind: span.kind, parts: transcript.parts(of: Int(span.start)..<Int(span.end)))
        }
    }

    private static func transcript(
        of numbers: [Int], in lines: [SeenLine], separator: (_ previous: CGRect, _ next: CGRect) -> String
    ) -> Transcript {
        var transcript = Transcript(), previous = CGRect.null
        for number in numbers {
            let line = lines[number]
            transcript.append(line.text, line: number, after: separator(previous, line.area))
            previous = line.area
        }
        return transcript
    }

    /// Secrets that go on in the next line. Numbers of cards may be broken at a space, everything else in between.
    private static func broken(in numbers: [Int], of lines: [SeenLine], known: [Find]) -> [Find] {
        let whole = finds(in: transcript(of: numbers, in: lines) { _, _ in "" }).filter { find in
            // An address that is complete at the end of its line does not go on in the next one.
            let isComplete = known.contains { $0.kind == .email && $0.parts.last == find.parts.first }
            return find.kind == .key || (find.kind == .email && !isComplete)
        }
        let spaced = finds(in: transcript(of: numbers, in: lines) { _, _ in " " }).filter { $0.kind == .card }
        return (whole + spaced).filter { $0.parts.count > 1 }
    }

    /// All of the words that a secret is in, because a part of a word has no place of its own.
    private static func area(of range: Range<Int>, in line: SeenLine) -> CGRect {
        let words = line.words().filter { $0.range.overlaps(range) }
        return words.isEmpty ? line.area : .around(words.map(\.area))
    }
}

extension FoundSecret.Kind {
    fileprivate init(_ kind: SecretKind) {
        switch kind {
        case .email: self = .email
        case .phone: self = .phone
        case .card: self = .card
        case .key: self = .key
        }
    }
}
