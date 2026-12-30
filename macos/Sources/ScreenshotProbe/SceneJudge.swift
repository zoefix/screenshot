import CoreGraphics
import ScreenshotCore
import ScreenshotKit
@testable import ReaderKit

/// What was measured in one picture, or in several of them together.
struct SceneScore {
    /// Lines that should be translated, and those of them that were found.
    var lines = 0
    var found = 0
    /// Texts that are still in their own language.
    var left = 0
    /// From the middle of the original to that of the translation: the largest one, in pixels. In letters of more than 15 points it
    /// counts less, the larger they are.
    var distance = 0.0
    /// A point and a half.
    static let mostDistance = 3.0
    /// Translations that have left what they stand on, or have run into another one.
    var outside = 0
    /// Pixels in texts that have to stay as they are.
    var changed = 0
    /// Texts that did not find enough room.
    var cut = 0
    /// Seconds until the first translations appear, and until all of them are there.
    var first = 0.0
    var all = 0.0
    /// The most memory that this process has had meanwhile, in MB.
    var memory = 0.0

    var share: Double { lines == 0 ? 100 : 100 * Double(found) / Double(lines) }

    /// The worst of both, or all together.
    mutating func add(_ other: SceneScore) {
        lines += other.lines
        found += other.found
        left += other.left
        distance = max(distance, other.distance)
        outside += other.outside
        changed += other.changed
        cut += other.cut
        first = max(first, other.first)
        all = max(all, other.all)
        memory = max(memory, other.memory)
    }
}

/// Compares a scene with its translation. Goes by nothing but the pixels and what is known about the scene.
struct SceneJudge {
    /// A finished translation, as the app gets it.
    typealias Piece = (atlas: Bitmap, block: LetteredBlock)

    let known: [TranslationScene.Known]
    let target: String
    let page: TranslationPage
    /// By the identifier of the block.
    let pieces: [Int: Piece]
    /// Before the translation, after it, and without any text.
    let picture: Bitmap
    let shown: Bitmap
    let blank: Bitmap

    /// The score without times, and which texts it is about.
    func judge() -> (score: SceneScore, remarks: [String]) {
        var score = SceneScore(), remarks: [String] = [], written: [Int: [CGRect]] = [:]
        for text in known where text.fate == .kept {
            let changed = text.lines.reduce(0) { $0 + differences(in: $1.insetBy(dx: -1, dy: -1)) }
            score.changed += changed
            if changed > 0 { remarks.append("changed: \(text.text)") }
        }
        for text in known where text.fate == .translated {
            let missing = text.lines.count { line in !page.blocks.contains { $0.lines.contains { covers($0, line) } } }
            score.lines += text.lines.count
            score.found += text.lines.count - missing
            if missing > 0 { remarks.append("not found: \(text.text)") }

            guard let block = block(of: text), let piece = pieces[block.id] else {
                score.left += 1
                remarks.append("not translated: \(text.text)")
                continue
            }
            let lines = lines(of: piece, color: text.color, size: text.size)
            guard let first = block.lines.first, !lines.isEmpty else { continue }
            written[block.id] = lines
            if !text.container.insetBy(dx: -1, dy: -1).contains(.around(lines)) {
                score.outside += 1
                remarks.append("outside: \(piece.block.text)")
            }
            // Where something else was read together with it, there is nothing to compare.
            guard covers(first, text.lines[0]) else { continue }
            let distance = distance(from: text, to: lines, piece.block.text) * min(1, 15 * SceneCanvas.scale / text.size)
            score.distance = max(score.distance, distance)
            if distance > SceneScore.mostDistance { remarks.append("off by \(Int(distance.rounded())) pixels: \(piece.block.text)") }
        }

        for (id, lines) in written {
            for (other, theirs) in written where other > id && lines.contains(where: { line in theirs.contains { overlap(line, $0) } }) {
                score.outside += 1
                remarks.append("overlapping: \(pieces[id]?.block.text ?? "") and \(pieces[other]?.block.text ?? "")")
            }
        }
        for piece in pieces.values where piece.block.isTruncated {
            score.cut += 1
            remarks.append("cut off: \(piece.block.text)")
        }
        return (score, remarks)
    }

    // MARK: Places

    private func covers(_ box: CGRect, _ line: CGRect) -> Bool { 2 * box.intersection(line).content >= line.content }

    /// Soft edges may touch.
    private func overlap(_ one: CGRect, _ other: CGRect) -> Bool {
        let common = one.intersection(other)
        return common.width > 1 && common.height > 1
    }

    private func block(of text: TranslationScene.Known) -> PageBlock? {
        page.blocks.first { block in block.lines.contains { covers($0, text.lines[0]) } }
    }

    /// How far people see the translation from where the original was. On a button that is also true from left to right.
    private func distance(from text: TranslationScene.Known, to lines: [CGRect], _ translation: String) -> Double {
        let whole = TextRuler(translation, language: target), about = lines[0].height / max(whole.top + whole.bottom, 0.1)
        let beginning = TextRuler.beginning(of: translation, language: target, width: lines[0].width / about + 0.2)
        let ruler = lines.count == 1 ? whole : TextRuler(beginning, language: target)
        // The letters of the line tell the size of the font, and that where the line runs.
        let size = lines[0].height / max(ruler.top + ruler.bottom, 0.1), middle = lines[0].minY + (ruler.top - ruler.middle) * size
        var distance = abs(middle - text.middle)
        if text.lines.count == 1, let last = lines.last, lines.count > 1 {
            // Two lines may share the place of a single one, half above it and half below.
            distance = min(distance, abs((middle + last.minY + (whole.top - whole.middle) * size) / 2 - text.middle))
        }
        guard text.isCentered else { return distance }
        return max(distance, abs(CGRect.around(lines).midX - CGRect.around(text.lines).midX))
    }

    // MARK: Pixels

    /// How many pixels of a box are not what they were.
    private func differences(in box: CGRect) -> Int {
        let area = PixelRect(around: box, in: CGRect(origin: .zero, size: picture.size))
        guard !area.isEmpty else { return 0 }
        return picture.read(area) { before in
            shown.read(area) { after in
                (0..<area.height).reduce(0) { sum, y in sum + (0..<area.width).count { before.pixel($0, y) != after.pixel($0, y) } }
            }
        }
    }

    /// The box around the letters of each line. What was put behind them does not count.
    private func lines(of piece: Piece, color: UInt32, size: CGFloat) -> [CGRect] {
        let area = PixelRect(around: piece.block.area, in: CGRect(origin: .zero, size: picture.size))
        let place = PixelRect(around: piece.block.place, in: CGRect(origin: .zero, size: piece.atlas.size))
        guard !area.isEmpty, area.width == place.width, area.height == place.height else { return [] }
        let rows = piece.atlas.read(place) { letters in
            blank.read(area) { ground in
                (0..<area.height).map { y -> ClosedRange<Int>? in
                    let columns = 0..<area.width, isLetter = { (x: Int) in letters.pixel(x, y).isLetter(color, over: ground.pixel(x, y)) }
                    guard let first = columns.first(where: isLetter), let last = columns.last(where: isLetter) else { return nil }
                    return first...last
                }
            }
        }

        var lines: [CGRect] = []
        for (y, row) in rows.enumerated() {
            guard let row else { continue }
            let box = CGRect(x: area.x + row.lowerBound, y: area.y + y, width: row.count, height: 1)
            // Between the strokes of 三 there is less room than between two lines.
            if let last = lines.last, box.minY - last.maxY < 0.12 * size {
                lines[lines.count - 1] = last.union(box)
            } else {
                lines.append(box)
            }
        }
        return lines
    }

    /// The picture with all of its translations, the way the app shows it. Nil when one of them does not fit into its place.
    static func showing(_ pieces: [Piece], on picture: Bitmap) -> Bitmap? {
        let bounds = CGRect(origin: .zero, size: picture.size)
        guard let result = picture.copy() else { return nil }
        for (atlas, block) in pieces where !block.area.isEmpty {
            guard bounds.contains(block.area), CGRect(origin: .zero, size: atlas.size).contains(block.place), block.area.size == block.place.size
            else { return nil }
            atlas.read(PixelRect(around: block.place, in: block.place)) { letters in
                result.write { bytes, stride in
                    let corner = bytes + Int(block.area.minY) * stride + Int(block.area.minX) * 4
                    for y in 0..<letters.height {
                        for x in 0..<letters.width {
                            let pixel = letters.pixel(x, y), target = corner + y * stride + x * 4
                            if pixel >> 24 > 0 { target.storeBytes(of: pixel.blended(over: target.load(as: UInt32.self)), as: UInt32.self) }
                        }
                    }
                }
            }
        }
        return result
    }
}

nonisolated extension PixelImage {
    fileprivate func pixel(_ x: Int, _ y: Int) -> UInt32 { data.load(fromByteOffset: y * stride + x * 4, as: UInt32.self) }
}

/// Pixels with the most significant byte for how opaque they are, and then red, green and blue.
nonisolated extension UInt32 {
    fileprivate func blended(over ground: UInt32) -> UInt32 {
        let rest = 255 - (self >> 24)
        guard rest > 0 else { return self }
        var result: UInt32 = 0
        for shift: UInt32 in [0, 8, 16, 24] {
            let channel = (self >> shift & 0xFF) + (ground >> shift & 0xFF) * rest / 255
            result |= Swift.min(channel, 255) << shift
        }
        return result
    }

    /// Whether it looks more like a letter than like what is behind it. Light around the letters does not.
    fileprivate func isLetter(_ color: UInt32, over ground: UInt32) -> Bool {
        guard self >> 24 > 0 else { return false }
        let seen = blended(over: ground)
        return seen.difference(from: color) < seen.difference(from: ground)
    }

    private func difference(from other: UInt32) -> Int {
        var sum = 0
        for shift: UInt32 in [0, 8, 16] { sum += abs(Int(self >> shift & 0xFF) - Int(other >> shift & 0xFF)) }
        return sum
    }
}
