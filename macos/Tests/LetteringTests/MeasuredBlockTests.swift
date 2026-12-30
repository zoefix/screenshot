import AppKit
import ScreenshotCore
import Testing
@testable import Lettering

/// Text that was drawn like that of an app, and what can be told about it from its pixels.
@Suite struct MeasuredBlockTests {
    struct Sample: Sendable, CustomTestStringConvertible {
        let text: String
        let language: String
        let isDense: Bool

        var testDescription: String { text }
    }

    static let samples = [
        Sample(text: "Create project", language: "en", isDense: false), Sample(text: "Point it at any folder", language: "en", isDense: false),
        // Without any high letter nobody can tell its size but by the text itself.
        Sample(text: "zoom", language: "en", isDense: false), Sample(text: "建立專案", language: "zh-Hant", isDense: true),
        Sample(text: "在设置里打开", language: "zh-Hans", isDense: true), Sample(text: "設定を開く", language: "ja", isDense: true),
        Sample(text: "설정 열기", language: "ko", isDense: true), Sample(text: "一二三", language: "zh-Hant", isDense: true),
    ]

    @Test(arguments: samples, [13, 15, 17, 28] as [CGFloat]) func looksAsLargeAsTheOriginal(sample: Sample, size: CGFloat) throws {
        let sheet = try Sheet(width: 40 + size * 16, height: 4 * size)
        let box = sheet.write(sample.text, x: 20, baseline: 2 * size, size: size, language: sample.language)
        // Reading is never exact.
        let found = try sheet.measured(sample.text, box.insetBy(dx: -1.5, dy: -1), language: sample.language, isDense: sample.isDense)
        let block = try #require(found)
        #expect(abs(block.style.size - size) <= max(0.5, 0.03 * size), "\(block.style.size)")
        #expect(block.style.lineHeight == nil && block.style.indent == 0 && block.lines.count == 1)
        // The text begins where it was put, whatever the first letter looks like.
        #expect(abs(block.area.minX - 20) <= 1)
        // Of capitals the middle is half way up, and of all others it is the middle of the letters.
        let middle = sample.isDense && sample.text != "一二三" ? box.midY : 2 * size - 0.3525 * size
        if sample.text != "一二三" { #expect(abs(block.middle - middle) <= 1) }
    }

    @Test func aTranslationTakesTheSamePlace() throws {
        let sheet = try Sheet(width: 240, height: 60), translated = try Sheet(width: 240, height: 60)
        let box = sheet.write("Create project", x: 30, baseline: 36, size: 15, weight: .semibold)
        let found = try sheet.measured("Create project", box, language: "en", isDense: false)
        let block = try #require(found)
        let place = BlockPlace(block.area, room: block.area.insetBy(dx: -20, dy: 0), middle: block.middle)
        let typeset = Typesetter.set("建立專案", "zh-Hant", block.style, place)
        translated.draw(typeset)
        let look = try #require(try translated.look(typeset.ink.insetBy(dx: -2, dy: -2), isDense: true))
        // The middle of the characters is where that of the capitals was, and the letters are as heavy as before.
        let ink = CGRect(x: look.ink.x, y: look.ink.y, width: look.ink.width, height: look.ink.height)
        #expect(abs(ink.midY / 2 - (36 - 0.3525 * 15)) <= 1)
        #expect(abs(ink.minX / 2 - 30) <= 1.5 && look.weight > 500)
        #expect(typeset.ink.insetBy(dx: -1, dy: -1).contains(CGRect(x: ink.minX / 2, y: ink.minY / 2, width: ink.width / 2, height: ink.height / 2)))
    }

    @Test func aParagraphHasItsLinesAndItsIndentation() throws {
        let sheet = try Sheet(width: 400, height: 120), lines = ["第一段的開頭會縮排兩個字寬，", "接下來的每一行都從左邊開始，寫到", "這裡為止。"]
        var boxes: [CGRect] = [], looks: [TextLook?] = []
        for (index, line) in lines.enumerated() {
            boxes.append(sheet.write(line, x: index == 0 ? 46 : 20, baseline: 30 + CGFloat(index) * 21, size: 13, language: "zh-Hant"))
            looks.append(try sheet.look(boxes[index].insetBy(dx: -1, dy: -1), isDense: true))
        }
        let found = MeasuredBlock(
            lines.joined(), language: "zh-Hant", looks: looks, boxes: boxes, isDense: true, isVertical: false, scale: 2)
        let block = try #require(found)
        #expect(block.style.size == 13 && abs((block.style.lineHeight ?? 0) - 21) <= 1.5 && abs(block.style.indent - 26) <= 2)
        #expect(abs(block.area.minX - 20) <= 1.5 && block.area.height > 50)
    }

    @Test func nothingToSeeIsNoBlock() throws {
        let sheet = try Sheet(width: 100, height: 40)
        let found = try sheet.measured("Nothing", CGRect(x: 10, y: 10, width: 50, height: 16), language: "en", isDense: false)
        #expect(found == nil)
    }
}
