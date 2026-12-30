import CoreGraphics
import Testing
@testable import ReaderKit

/// The readings are those of macOS 27.
@Suite struct SecondLookTests {
    /// A reading in which every letter is ten pixels wide, and every character of a dense writing twenty.
    private func reading(_ text: String, confidence: Double = 1) -> SeenLine {
        var words: [SeenWord] = [], x: CGFloat = 0, start = 0
        for letter in text {
            let width: CGFloat = letter.isDense ? 20 : 10, range = start..<start + letter.utf16.count
            let area = CGRect(x: x, y: 0, width: width, height: 20)
            x += width
            start = range.upperBound
            guard !letter.isWhitespace else { continue }
            if let last = words.last, last.range.upperBound == range.lowerBound, !letter.isDense, text.part(last.range).first?.isDense == false {
                words[words.count - 1] = SeenWord(range: last.range.lowerBound..<range.upperBound, area: last.area.union(area))
            } else {
                words.append(SeenWord(range: range, area: area))
            }
        }
        return SeenLine(text: text, area: .around(words.map(\.area)), confidence: confidence) { [words] in words }
    }

    private func line(_ latin: String, _ dense: String) -> String? {
        SecondLook(latin: reading(latin), dense: reading(dense))?.line.text
    }

    @Test func eachReadingCountsForWhatItKnows() {
        #expect(line("#E Screenshot EE! Finder # Applications", "把 Screenshot 拖到 Finder的 Applications")
            == "把 Screenshot 拖到 Finder 的 Applications")
        #expect(line("Terminal $1 brew install ffmpeg 1", "在Terminal執行 brew install ffmpeg 後重開")
            == "在Terminal 執行 brew install ffmpeg 後重開")
        // Chinese parentheses would be too wide for English, and the model for Chinese has no 0 in version numbers.
        #expect(line("Docker v0.2.0 (Apple Silicon) TÄ", "Docker vO.2.0 （Apple Silicon） 下載") == "Docker v0.2.0 (Apple Silicon) 下載")
        #expect(line("Findero||A Applications EL 217|", "Finder에서 Applications 폴더 열기") == "Finder에서 Applications 폴더 열기")
        #expect(line("SSESWEARE", "螢幕截圖會留在這台電腦上") == "螢幕截圖會留在這台電腦上")
    }

    @Test func whatIsMissingAltogetherFindsItsPlace() {
        #expect(line("The word means screen in Chinese", "The word 螢幕 means screen in Chinese") == "The word 螢幕 means screen in Chinese")
        #expect(line("Settings", "Settings設定") == "Settings設定")
        #expect(line("Settings", "設定 Settings") == "設定 Settings")
    }

    @Test func signsBetweenCharactersAreAsWideAsThose() {
        #expect(line("E Return, #* Esc E", "按 Return，再按 Esc 離開") == "按 Return，再按 Esc 離開")
        #expect(line("Save, then print", "Save，then 列印") == "Save, then 列印")
    }

    @Test func withoutAnythingNewTheFirstReadingStays() {
        #expect(line("return -1.5 }", "return -1.5 ｝") == nil)
        // The model for Chinese takes signs for characters that look like them.
        #expect(line("Press Q 9 1", "Press 个 8 1") == nil)
        #expect(line("return -1.5 }", "return -1.5 子") == nil)
        #expect(line("Settings", "") == nil)
    }

    @Test func everyWordKeepsItsPlace() throws {
        let latin = reading("AB #E Finder"), dense = reading("AB 設定 Finder", confidence: 0.5)
        let line = try #require(SecondLook(latin: latin, dense: dense)?.line), words = line.words()
        #expect(line.text == "AB 設定 Finder" && line.confidence == 0.5)
        #expect(words.map { String(line.text.part($0.range)) } == ["AB", "設", "定", "Finder"])
        // Where each reading has seen what comes from it.
        #expect(words.map(\.area.minX) == [0, 30, 50, 60])
        #expect(line.area == CGRect(x: 0, y: 0, width: 140, height: 20))
    }

    @Test func aWordThatOnlyBeginsWellIsCut() throws {
        let line = try #require(SecondLook(latin: reading("Findero||A it"), dense: reading("Finder에서 it"))?.line)
        #expect(line.text == "Finder에서 it")
        let words = line.words()
        #expect(words.map { String(line.text.part($0.range)) } == ["Finder", "에", "서", "it"])
        #expect(words[0].area == CGRect(x: 0, y: 0, width: 60, height: 20))
        for (word, next) in zip(words, words.dropFirst()) { #expect(word.range.upperBound <= next.range.lowerBound) }
    }
}
