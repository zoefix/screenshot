import CoreGraphics
import CoreText
import CoreVideo
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct ProofreaderTests {
    /// Whose characters the system draws in a text that does not say which. The strokes of some are different.
    static let forms = ["zh-Hant", "zh-Hans"]

    /// What the proofreader makes of a line when the model has read something else than what is there. Each character
    /// of `read` stands for one of `text`, with `_` for those that were lost.
    private func corrected(
        _ text: String, read: String, size: CGFloat = 26, font name: String? = nil, form: String = "zh-Hant", isDark: Bool = false
    ) throws -> (text: String, words: [String], areas: [CGRect]) {
        let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB)), picture = try #require(Bitmap(width: 1200, height: 80, colorSpace: sRGB))
        let font = try #require(name.map { CTFontCreateWithNameAndOptions($0 as CFString, size, nil, .preventAutoDownload) } ?? CTFontCreateUIFontForLanguage(.system, size, form as CFString))
        let attributes = [kCTFontAttributeName: font, kCTForegroundColorAttributeName: CGColor(gray: isDark ? 0.95 : 0.1, alpha: 1)] as CFDictionary
        let string = try #require(CFAttributedStringCreate(nil, text as CFString, attributes)), line = CTLineCreateWithAttributedString(string)
        try picture.write { bytes, stride in
            let context = try #require(CGContext(
                data: bytes, width: 1200, height: 80, bitsPerComponent: 8, bytesPerRow: stride, space: sRGB,
                bitmapInfo: Bitmap.info.rawValue))
            context.setFillColor(CGColor(gray: isDark ? 0.15 : 0.98, alpha: 1))
            context.fill(CGRect(x: 0, y: 0, width: 1200, height: 80))
            context.textPosition = CGPoint(x: 40, y: 30)
            CTLineDraw(line, context)
            context.flush()
        }

        // The box of a letter reaches to the next one that was read, as with Vision.
        func edge(_ index: Int) -> CGFloat { 40 + CTLineGetOffsetForStringIndex(line, index, nil) }
        let top = 50 - 1.1 * size, height = 1.4 * size, letters = Array(zip(read, text.indices.map { $0.utf16Offset(in: text) }))
        var seen = "", units: [Proofreader.Unit] = [], words: [SeenWord] = []
        for (number, (letter, index)) in letters.enumerated() where letter != "_" {
            let next = letters.dropFirst(number + 1).first { $0.0 != "_" && !$0.0.isWhitespace }
            let place = seen.utf16.count..<seen.utf16.count + letter.utf16.count
            seen.append(letter)
            guard !letter.isWhitespace else { continue }
            let box = CGRect(x: edge(index), y: top, width: (next.map { edge($0.1) } ?? edge(text.utf16.count)) - edge(index), height: height)
            if let last = units.last, !letter.isDense, !last.isDense, last.range.upperBound == place.lowerBound {
                let whole = last.range.lowerBound..<place.upperBound
                units[units.count - 1] = Proofreader.Unit(isDense: false, range: whole, box: last.box.union(box), lastLetter: box.minX)
                words[words.count - 1] = SeenWord(range: whole, area: last.box.union(box))
            } else {
                units.append(Proofreader.Unit(isDense: letter.isDense, range: place, box: box, lastLetter: box.minX))
                words.append(SeenWord(range: place, area: box))
            }
        }

        let area = CGRect(x: 40, y: top, width: edge(text.utf16.count) - 40, height: height), buffer = try buffer(of: picture)
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        let corrections = try #require(Proofreader(buffer)).corrections(of: seen, units, in: area)
        let result = SeenLine(text: seen, area: area, confidence: 1) { [words] in words }.corrected(corrections)
        let found = result.words()
        return (result.text, found.map { String(result.text.part($0.range)) }, found.map(\.area))
    }

    private func buffer(of picture: Bitmap) throws -> CVPixelBuffer {
        let job = try CheckedJob(ReadJob(region: CGRect(origin: .zero, size: picture.size), scale: 2), of: picture.surface)
        let tile = Tile(area: CGRect(origin: .zero, size: picture.size), width: picture.width, height: picture.height, inset: .zero, zoom: 1)
        return try Painter(job: job).picture(of: tile)
    }

    @Test(arguments: [18, 26, 40] as [CGFloat], forms) func findsWhatWasLost(size: CGFloat, form: String) throws {
        #expect(try corrected("他的意見是對的", read: "他_意見是對_", size: size, form: form).text == "他的意見是對的")
        #expect(try corrected("的確是這樣沒錯", read: "_確是這樣沒錯", size: size, form: form).text == "的確是這樣沒錯")
        #expect(try corrected("與系統視窗相同", read: "與系統視_相同", size: size, form: form, isDark: true).text == "與系統視窗相同")
        #expect(try corrected("這是我的書", read: "這是我_書", size: size, font: "STSongti-TC-Regular").text == "這是我的書")
    }

    @Test func spacesStayNextToLatinLetters() throws {
        #expect(try corrected("Finder 的 Applications", read: "Finder _ Applications").text == "Finder 的 Applications")
        #expect(try corrected("使用者的 Mac 上", read: "使用者_ Mac 上").text == "使用者的 Mac 上")
        #expect(try corrected("用過的Mac的人", read: "用過_Mac_人").text == "用過的Mac的人")
    }

    @Test(arguments: forms) func onlyWhatIsThereComesBack(form: String) throws {
        // Another character that was lost, a wide space, and a line in which nothing is wrong.
        for (text, read) in [("他說意見是對啊", "他_意見是對_"), ("左邊　　右邊", "左邊　　右邊"), ("他的意見是對的", "他的意見是對的"), ("我的「照片」", "我的「照片」")] {
            #expect(try corrected(text, read: read, form: form).text == read.filter { $0 != "_" })
        }
    }

    @Test(arguments: forms) func theShapeDecidesBetweenDoubles(form: String) throws {
        #expect(try corrected("沒有更新的歷史", read: "没有更新旳歴史", form: form).text == "沒有更新的歷史")
        #expect(try corrected("与系统窗口一同启动", read: "与系统歯口一同后动", form: form).text == "与系统窗口一同启动")
        // These are what they look like.
        for text in ["收録の歴史を検査", "前后左右有口井", "項目自己已經", "通過接口", "牙齒和細菌"] {
            #expect(try corrected(text, read: text, form: form).text == text)
        }
        #expect(try corrected("録音と画面の設定", read: "録音と画面の設定", font: "HiraginoSans-W3").text == "録音と画面の設定")
    }

    @Test func fontsThatAreMissingAreNotWaitedFor() throws {
        let substitute = Shape.Substitute(type: .system, language: "zh-Hant")
        #expect(Shape.font(named: "NoSuchFont-Regular") == nil)
        #expect(Shape.font(named: "NoSuchFont-Regular", or: substitute) != nil)
        // One that every Mac has.
        #expect(Shape.font(named: "Helvetica") != nil)
        // Regular and bold, and once more where the strokes are different.
        #expect(Shape.shapes(of: "的").count >= 2 && Shape.shapes(of: "窗").count > Shape.shapes(of: "的").count)
    }

    @Test func everyWordHasAPlaceOfItsOwn() throws {
        let line = try corrected("Finder 的 Applications 是他的", read: "Finder _ Applications 是他_")
        #expect(line.text == "Finder 的 Applications 是他的")
        #expect(line.words == ["Finder", "的", "Applications", "是", "他", "的"])
        for (area, next) in zip(line.areas, line.areas.dropFirst()) { #expect(area.maxX <= next.minX + 3 && area.width > 10) }
    }
}
