import CoreGraphics
import Foundation
import Testing
@testable import Lettering

@Suite struct BlockStyleTests {
    @Test func recognizesTheEdgeAlongWhichLinesBegin() {
        func lines(_ places: [(CGFloat, CGFloat)]) -> [CGRect] { places.enumerated().map { CGRect(x: $1.0, y: CGFloat($0) * 20, width: $1.1, height: 14) } }
        #expect(BlockStyle.alignment(of: lines([(10, 300), (10, 280), (10.5, 90)]), in: nil) == .leading)
        #expect(BlockStyle.alignment(of: lines([(10, 300), (60, 200), (110, 100)]), in: nil) == .center)
        #expect(BlockStyle.alignment(of: lines([(10, 300), (110, 200), (210, 100)]), in: nil) == .trailing)
        let button = CGRect(x: 0, y: 0, width: 120, height: 30)
        #expect(BlockStyle.alignment(of: [CGRect(x: 30, y: 8, width: 60, height: 14)], in: button) == .center)
        #expect(BlockStyle.alignment(of: [CGRect(x: 10, y: 8, width: 60, height: 14)], in: button) == .leading)
        #expect(BlockStyle.alignment(of: [CGRect(x: 52, y: 8, width: 60, height: 14)], in: button) == .trailing)
        #expect(BlockStyle.alignment(of: [CGRect(x: 470, y: 8, width: 60, height: 14)], in: CGRect(x: 0, y: 0, width: 1000, height: 30)) == .leading)
    }

    @Test func colorsStayUnlessNobodyCouldReadThem() {
        #expect(BlockStyle.readable(0x1C1C1E, on: 0xFFFFFF) == 0x1C1C1E)
        let gray = BlockStyle.readable(0xB0B0B0, on: 0xFFFFFF), pale = BlockStyle.readable(0x404040, on: 0x202020)
        #expect(BlockStyle.contrast(gray, 0xFFFFFF) >= 4.5 && gray < 0xB0B0B0)
        #expect(BlockStyle.contrast(pale, 0x202020) >= 4.5 && pale > 0x404040)
        #expect(abs(BlockStyle.contrast(0, 0xFFFFFF) - 21) < 0.01)
    }
}

@Suite struct BlockRoomTests {
    private let bounds = CGRect(x: 0, y: 0, width: 400, height: 300)

    @Test func reachesToTheNextBlock() {
        let areas = [CGRect(x: 20, y: 20, width: 80, height: 16), CGRect(x: 200, y: 22, width: 60, height: 16), CGRect(x: 20, y: 60, width: 100, height: 16)]
        let rooms = BlockRoom.rooms(for: areas, containers: [nil, nil, nil], alignments: [.leading, .leading, .leading], in: bounds)
        #expect(rooms[0].minX == 20 && rooms[0].maxX == 194 && rooms[0].maxY == 57)
        #expect(rooms[1].maxX > 370 && rooms[2].maxY > 280)
    }

    @Test func staysInsideOfAButton() {
        let button = CGRect(x: 100, y: 100, width: 90, height: 30), text = CGRect(x: 120, y: 108, width: 50, height: 14)
        let room = BlockRoom.rooms(for: [text], containers: [button], alignments: [.center], in: bounds)[0]
        #expect(button.contains(room) && room.midX == text.midX && room.width >= text.width)
    }

    @Test func neverLosesTheOriginalPlace() {
        // Boxes that overlap, as reading sometimes finds them.
        let areas = [CGRect(x: 20, y: 20, width: 100, height: 20), CGRect(x: 90, y: 24, width: 100, height: 20)]
        for (room, area) in zip(BlockRoom.rooms(for: areas, containers: [nil, nil], alignments: [.leading, .leading], in: bounds), areas) {
            #expect(room.contains(area))
        }
    }
}

@Suite struct TypesetterTests {
    private let style = BlockStyle(size: 14)

    @Test func aShortTextKeepsItsSizeAndItsPlace() {
        let area = CGRect(x: 40, y: 40, width: 120, height: 17)
        let typeset = Typesetter.set("建立專案", language: "zh-Hant", style: style, area: area, room: area.insetBy(dx: 0, dy: 0))
        #expect(typeset.size == 14 && !typeset.isTruncated && typeset.frame.minX == 40 && abs(typeset.frame.midY - area.midY) < 2)
    }

    @Test func aButtonStaysInTheMiddle() {
        let area = CGRect(x: 40, y: 40, width: 50, height: 17), centered = BlockStyle(size: 14, alignment: .center)
        let typeset = Typesetter.set("取消", language: "zh-Hant", style: centered, area: area, room: area.insetBy(dx: -20, dy: 0))
        #expect(abs(typeset.frame.midX - area.midX) < 0.5)
    }

    @Test func aLongTextGetsMoreLinesThenSmallerThenCutOff() {
        let text = "Point Aurora at any folder. It rebuilds only what you have touched, and nothing else.", area = CGRect(x: 0, y: 0, width: 200, height: 17)
        let tall = Typesetter.set(text, language: "en", style: style, area: area, room: CGRect(x: 0, y: 0, width: 200, height: 80))
        #expect(tall.size == 14 && !tall.isTruncated && tall.frame.height > 40 && tall.frame.maxX <= 200.5)
        let low = Typesetter.set(text, language: "en", style: style, area: area, room: CGRect(x: 0, y: 0, width: 230, height: 46))
        #expect(low.size < 14 && low.size >= 11.2 && !low.isTruncated)
        let tiny = Typesetter.set(text, language: "en", style: style, area: area, room: area)
        #expect(tiny.isTruncated && tiny.size >= 11 && tiny.frame.maxX <= 200.5)
    }

    @Test func aParagraphKeepsItsWidth() {
        let paragraph = BlockStyle(size: 14, lineHeight: 20), area = CGRect(x: 0, y: 0, width: 220, height: 57)
        let typeset = Typesetter.set("把 Aurora 指向任何資料夾。只有你改過的部分會重新建置。", language: "zh-Hant", style: paragraph, area: area, room: CGRect(x: 0, y: 0, width: 600, height: 57))
        #expect(typeset.frame.width <= 221 && typeset.size == 14)
    }

    @Test func thereIsAirBetweenTheScripts() {
        #expect(LetteredText.seams(in: "把Aurora指向 folder，3個") == [0, 6, 18])
        #expect(LetteredText.seams(in: "Hello, world 1").isEmpty && LetteredText.seams(in: "").isEmpty)
    }

    @Test func knowsHowMuchFits() {
        let room = CGRect(x: 0, y: 0, width: 280, height: 40)
        #expect((38...42).contains(Typesetter.capacity(of: room, language: "zh-Hant", style: style)))
        #expect(Typesetter.capacity(of: room, language: "en", style: style) > 70 && Typesetter.capacity(of: .zero, language: "en", style: style) == 1)
    }

    @Test(arguments: ["", "\n\n", "👩‍👩‍👧‍👦👩‍👩‍👧‍👦", String(repeating: "長", count: 5000)]) func survivesAnything(text: String) {
        let area = CGRect(x: 0, y: 0, width: 30, height: 10)
        let typeset = Typesetter.set(text, language: "zh-Hant", style: style, area: area, room: area)
        let context = CGContext(data: nil, width: 60, height: 40, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        typeset.draw(in: context!)
        #expect(typeset.size > 0)
    }
}
