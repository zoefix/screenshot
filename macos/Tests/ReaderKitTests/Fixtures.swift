import CoreGraphics
import CoreText
import Foundation
import ScreenshotKit
import Testing
@testable import ReaderKit

/// A line whose letters all have a place: Latin and Hebrew ones are half as wide as the line is high, all others as
/// wide as that.
struct MadeLine {
    enum Way { case right, left, down }

    let text: String
    private let boxes: [CGRect]

    /// `x` and `y` are where the line begins, and `y` is its top.
    init(_ text: String, x: CGFloat, y: CGFloat, height: CGFloat = 30, way: Way = .right) {
        self.text = text
        var start = way == .down ? y : x
        boxes = text.map { letter -> CGRect in
            let width = letter.isNarrow ? height / 2 : height
            defer { start += way == .left ? -width : width }
            switch way {
            case .right: return CGRect(x: start, y: y, width: width, height: height)
            case .left: return CGRect(x: start - width, y: y, width: width, height: height)
            case .down: return CGRect(x: x, y: start, width: height, height: width)
            }
        }
    }

    var area: CGRect { .around(boxes) }

    /// Where some of the letters are, counted in UTF-16 units.
    func place(of range: Range<Int>) -> CGRect {
        var places: [CGRect] = [], start = 0
        for (letter, box) in zip(text, boxes) {
            if range.contains(start) { places.append(box) }
            start += letter.utf16.count
        }
        return .around(places)
    }

    /// What can be seen of it in a part of the image. A letter that the edge has cut is taken for another one, or for
    /// none if most of it is missing.
    func seen(in tile: CGRect) -> SeenLine? {
        var text = "", words: [SeenWord] = []
        for (letter, box) in zip(self.text, boxes) {
            let part = box.intersection(tile), share = part.content / box.content
            guard share >= 0.4 else { continue }
            guard letter != " " else {
                if !words.isEmpty { text += " " }
                continue
            }
            let isInWord = letter.isNarrow && text.last?.isNarrow == true && text.last != " "
            let word = isInWord ? words.removeLast() : SeenWord(range: text.utf16.count..<text.utf16.count, area: .null)
            text += share < 0.9 ? "?" : String(letter)
            words.append(SeenWord(range: word.range.lowerBound..<text.utf16.count, area: word.area.union(part)))
        }
        guard !words.isEmpty else { return nil }
        while text.last == " " { text.removeLast() }
        return SeenLine(text: text, area: .around(words.map(\.area)), confidence: 1) { [words] in words }
    }
}

extension Character {
    fileprivate var isNarrow: Bool { isASCII || unicodeScalars.contains { (0x590...0x5FF).contains($0.value) } }
}

/// White, with something on it. The context counts from the bottom.
func picture(width: Int, height: Int, _ draw: (CGContext) throws -> Void) throws -> Bitmap {
    let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
    let picture = try #require(Bitmap(width: width, height: height, colorSpace: sRGB))
    try picture.write { bytes, stride in
        let context = try #require(CGContext(
            data: bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB,
            bitmapInfo: Bitmap.info.rawValue))
        context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        try draw(context)
        context.flush()
    }
    return picture
}

/// Each pixel is `0xAARRGGBB`.
func pixels(width: Int, height: Int, _ color: (_ x: Int, _ y: Int) -> UInt32) throws -> Bitmap {
    let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
    let picture = try #require(Bitmap(width: width, height: height, colorSpace: sRGB))
    picture.write { bytes, stride in
        for y in 0..<height {
            for x in 0..<width { bytes.storeBytes(of: color(x, y), toByteOffset: y * stride + x * 4, as: UInt32.self) }
        }
    }
    return picture
}

extension CGContext {
    /// Black, in the font of the system. `y` is the line that the letters stand on.
    func write(_ text: String, x: CGFloat, y: CGFloat, size: CGFloat) throws {
        let font = try #require(CTFontCreateUIFontForLanguage(.system, size, nil))
        let attributes = [kCTFontAttributeName: font] as CFDictionary
        let line = try #require(CFAttributedStringCreate(nil, text as CFString, attributes))
        textPosition = CGPoint(x: x, y: y)
        CTLineDraw(CTLineCreateWithAttributedString(line), self)
    }
}

extension ReadJob {
    /// All of a picture.
    init(
        _ picture: Bitmap, scale: Double = 2, findsText: Bool = false, findsCodes: Bool = false, findsWords: Bool = false,
        findsSecrets: Bool = false
    ) {
        self.init(
            region: CGRect(origin: .zero, size: picture.size), scale: scale, findsText: findsText,
            findsCodes: findsCodes, findsWords: findsWords, findsSecrets: findsSecrets, languages: ["zh-Hant", "en"])
    }
}

extension String {
    /// Empty when it is nowhere.
    func utf16Range(of part: String) -> Range<Int> {
        range(of: part).map { $0.lowerBound.utf16Offset(in: self)..<$0.upperBound.utf16Offset(in: self) } ?? 0..<0
    }
}
