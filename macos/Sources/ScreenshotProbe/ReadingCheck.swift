import CoreGraphics
import CoreText
import Foundation
import ScreenshotKit
@testable import ReaderKit

/// Reads screens full of text of which every line is known, to tell how much of it the system gets right. That differs
/// with the version of macOS and with the size of the pictures that it is given.
struct ReadingCheck {
    /// Text with its place on the screen.
    private struct Line {
        let text: String
        let area: CGRect
    }

    private struct Score {
        var lines = 0
        var right = 0
        var missing = 0
        var letters = 0
        var off = 0
        var seconds = 0.0
    }

    /// Always the same, so that two runs can be compared.
    private struct Dice: RandomNumberGenerator {
        var state: UInt64

        mutating func next() -> UInt64 {
            state &+= 0x9E37_79B9_7F4A_7C15
            var mixed = state
            mixed = (mixed ^ (mixed >> 30)) &* 0xBF58_476D_1CE4_E5B9
            mixed = (mixed ^ (mixed >> 27)) &* 0x94D0_49BB_1331_11EB
            return mixed ^ (mixed >> 31)
        }
    }

    private static let fonts = [nil, nil, "PingFangTC-Regular", "Helvetica", "STHeitiTC-Medium", "PingFangSC-Semibold", "TimesNewRomanPSMT"]
    private static let screens = [CGSize(width: 5120, height: 2880), CGSize(width: 3456, height: 2234), CGSize(width: 1600, height: 1000), CGSize(width: 900, height: 500)]

    /// Texts by language: from the files of the app's own texts, or from others with one text in each line.
    private let texts: [(name: String, lines: [String])]
    private let isLoud: Bool

    init(files: [URL], isLoud: Bool) throws {
        var texts: [String: [String]] = [:]
        for file in files {
            guard file.pathExtension == "json" else {
                texts[file.deletingPathExtension().lastPathComponent] = try String(contentsOf: file, encoding: .utf8).split(separator: "\n").map(String.init)
                continue
            }
            for entry in try JSONDecoder().decode([String: [String: String]].self, from: Data(contentsOf: file)).values {
                for (language, text) in entry { texts[language, default: []].append(text) }
            }
        }
        self.texts = texts.map { name, lines in
            (name, Array(Set(lines.filter { $0.count > 3 && !$0.contains("%") && !$0.contains("{") && !$0.contains("\n") && !$0.contains("|") })).sorted())
        }.sorted { $0.name < $1.name }
        self.isLoud = isLoud
    }

    func run(rounds: Int) async throws {
        print("macOS", ProcessInfo.processInfo.operatingSystemVersionString, "for somebody who reads", Locale.preferredLanguages.joined(separator: ", "))
        for (name, lines) in texts {
            for screen in Self.screens {
                for isPlain in [false, true] {
                    var score = Score()
                    for round in 0..<rounds {
                        var dice = Dice(state: UInt64(round * 7 + 1))
                        try await read(lines.shuffled(using: &dice), on: screen, isPlain: isPlain, isDark: round % 2 == 1, &dice, &score)
                    }
                    print(String(
                        format: "%@ %4.0f × %4.0f %@: %d of %d lines right, %d missing, %.2f%% of the letters off, %.2f s each", name,
                        screen.width, screen.height, isPlain ? "plain" : "mixed", score.right, score.lines, score.missing,
                        100 * Double(score.off) / Double(max(score.letters, 1)), score.seconds / Double(rounds)))
                }
            }
        }
    }

    private func read(
        _ texts: [String], on screen: CGSize, isPlain: Bool, isDark: Bool, _ dice: inout Dice, _ score: inout Score
    ) async throws {
        guard let picture = Bitmap(width: Int(screen.width), height: Int(screen.height), colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!) else { return }
        let lines = draw(texts, on: picture, isPlain: isPlain, isDark: isDark, &dice)
        let start = ContinuousClock.now
        let result = try await ImageReader.read(picture.surface, job: ReadJob(region: CGRect(origin: .zero, size: screen), scale: 2, findsText: true, findsWords: true))
        score.seconds += (ContinuousClock.now - start) / .seconds(1)
        let found = result.blocks.flatMap(\.lines)
        for line in lines {
            let parts = found.filter { $0.area.midY > line.area.minY && $0.area.midY < line.area.maxY && $0.area.midX > line.area.minX && $0.area.midX < line.area.maxX }
            let text = parts.sorted { $0.area.minX < $1.area.minX }.map(\.text).joined()
            let (wanted, seen) = (Self.plain(line.text), Self.plain(text)), off = Self.distance(wanted, seen)
            score.lines += 1
            score.letters += wanted.count
            score.off += off
            score.right += off == 0 ? 1 : 0
            score.missing += parts.isEmpty ? 1 : 0
            if isLoud, off > 0 { print("  \(line.text)\n  \(text)\n") }
        }
    }

    /// Columns of different widths, each with a size and a font of its own, like the windows on a screen. A plain one
    /// has small text everywhere, like a terminal.
    private func draw(_ texts: [String], on picture: Bitmap, isPlain: Bool, isDark: Bool, _ dice: inout Dice) -> [Line] {
        var lines: [Line] = []
        let common = [18, 20, 22, 24].randomElement(using: &dice) as CGFloat?
        picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: Bitmap.info.rawValue) else { return }
            context.setFillColor(CGColor(gray: isDark ? 0.12 : 1, alpha: 1))
            context.fill(CGRect(origin: .zero, size: picture.size))
            var left: CGFloat = 24, next = 0
            while left < CGFloat(picture.width) - 300 {
                let own: CGFloat = [18, 20, 22, 24, 26, 26, 28, 32, 40].randomElement(using: &dice)!, size = isPlain ? common ?? own : own
                let name = isPlain ? nil : Self.fonts.randomElement(using: &dice)!
                let font = name.map { CTFontCreateWithNameAndOptions($0 as CFString, size, nil, .preventAutoDownload) } ?? CTFontCreateUIFontForLanguage(.system, size, nil)!
                let width = CGFloat.random(in: 400...1500, using: &dice).rounded()
                let isBoxed = Bool.random(using: &dice) && !isPlain, column = CGRect(x: left - 16, y: 0, width: width + 24, height: CGFloat(picture.height))
                if isBoxed {
                    context.setFillColor(isDark ? CGColor(srgbRed: 0.16, green: 0.18, blue: 0.24, alpha: 1) : CGColor(srgbRed: 0.93, green: 0.95, blue: 0.98, alpha: 1))
                    context.fill(column)
                }
                var top: CGFloat = 20
                while top + 1.8 * size < CGFloat(picture.height) {
                    let color = CGColor(gray: isDark ? 0.92 : 0.12, alpha: 1), text = texts[next % texts.count]
                    let attributes = [kCTFontAttributeName: font, kCTForegroundColorAttributeName: color] as CFDictionary
                    let line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, attributes)!)
                    let length = CTLineGetTypographicBounds(line, nil, nil, nil)
                    next += 1
                    // What does not fit stays away, as a cut line cannot be right.
                    if length < width, left + length < CGFloat(picture.width) - 8 {
                        context.textPosition = CGPoint(x: left, y: CGFloat(picture.height) - top - 1.2 * size)
                        CTLineDraw(line, context)
                        lines.append(Line(text: text, area: CGRect(x: left, y: top, width: length, height: 1.6 * size)))
                        top += (Bool.random(using: &dice) ? 1.6 : 2.4) * size
                    } else if next > 40 * texts.count {
                        return
                    }
                }
                left += width + 40
            }
            context.flush()
        }
        return lines
    }

    /// Without spaces, and without differences in width or in the form of a quote.
    private static func plain(_ text: String) -> [Character] {
        var result: [Character] = []
        for letter in text where !letter.isWhitespace {
            let value = letter.unicodeScalars.first!.value
            let narrow = (0xFF01...0xFF5E).contains(value) ? Character(Unicode.Scalar(value - 0xFEE0)!) : letter
            switch narrow {
            case "’", "‘": result.append("'")
            case "“", "”", "„": result.append("\"")
            case "–", "—", "‑": result.append("-")
            case "…", "⋯", ".": if result.last != "." { result.append(".") }
            case "·", "・", "•", "‧": result.append("·")
            default: result.append(narrow)
            }
        }
        return result
    }

    private static func distance(_ text: [Character], _ other: [Character]) -> Int {
        var row = Array(0...other.count)
        for (i, letter) in text.enumerated() {
            var diagonal = row[0]
            row[0] = i + 1
            for (j, candidate) in other.enumerated() {
                let cost = min(row[j + 1] + 1, row[j] + 1, diagonal + (letter == candidate ? 0 : 1))
                diagonal = row[j + 1]
                row[j + 1] = cost
            }
        }
        return row[other.count]
    }
}
