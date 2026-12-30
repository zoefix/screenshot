import CoreGraphics
import Testing
@testable import ReaderKit

@Suite struct LookalikesTests {
    private func resolved(_ texts: String...) -> [String] {
        Lookalikes.resolved(in: texts.map { SeenLine(text: $0, area: .zero, confidence: 1) { [] } }).map(\.text)
    }

    @Test func aWordHasOneWritingOnly() {
        // The first letters are Cyrillic.
        #expect(resolved("Сopy", "Сору the рage", "Paste") == ["Copy", "Copy the page", "Paste"])
        #expect(resolved("НО") == ["HO"])
    }

    @Test func realCyrillicStays() {
        #expect(resolved("Но это не так", "НО", "Сopy") == ["Но это не так", "НО", "Copy"])
        // Here the Latin letters are the wrong ones.
        #expect(resolved("Нaстройки") == ["Настройки"])
        #expect(resolved("Ελλάδα", "naïve") == ["Ελλάδα", "naïve"])
    }

    @Test func aZeroMayHaveAStroke() {
        #expect(resolved("let margin = 12.ø", "1Ø0 %", "smørrebrød") == ["let margin = 12.0", "100 %", "smørrebrød"])
    }

    @Test func aDiameterIsNoZero() {
        #expect(resolved("Ø25 mm", "M8×Ø12", "Ø 8") == ["Ø25 mm", "M8×Ø12", "Ø 8"])
        #expect(resolved("ø8:30", "12.Ø") == ["08:30", "12.0"])
    }

    @Test func aProgramHasNarrowSigns() {
        #expect(resolved("func show（at point：CGPoint）｛") == ["func show(at point:CGPoint){"])
        #expect(resolved("orderFront（） ／／不搶走焦點") == ["orderFront() //不搶走焦點"] && resolved("/／ 讓面板在前面") == ["// 讓面板在前面"])
        #expect(resolved("已選取（3 封）", "設定（）", "OK！", "Wi-Fi（5 GHz）") == ["已選取（3 封）", "設定（）", "OK！", "Wi-Fi（5 GHz）"])
    }
}

@Suite struct ShortcutFinderTests {
    private func piece(_ text: String, x: CGFloat, end: CGFloat? = nil, row: Int, isKept: Bool = false) -> Piece {
        let width = CGFloat(text.count) * 16, area = CGRect(x: end.map { $0 - width } ?? x, y: CGFloat(row) * 60, width: width, height: 28)
        return Piece(kind: .button, text: text, area: area, lines: [area], isKept: isKept)
    }

    @Test(arguments: [
        ("⌘O", true), ("↑みZ", true), ("^AF", true), ("^みF", true), ("おC", true), ("Aみ", true), ("HV", true), ("DHZ", true), ("JC", true),
        ("→HZ", true), ("HO", false), ("LAT", false), ("On", false), ("Off", false), ("是", false), ("圖片", false), ("7", false), ("Copy", false),
        ("⌘ is a key", false), ("", false),
    ]) func knowsWhatNobodyWouldWrite(text: String, isShortcut: Bool) {
        #expect(ShortcutFinder.isShortcut(text) == isShortcut)
    }

    /// In a menu one that can be told is enough for all that end at the same place.
    @Test func aColumnTellsTogether() {
        let menu = [
            piece("Open…", x: 100, row: 0), piece("HO", x: 0, end: 580, row: 0), piece("Paste", x: 100, row: 1), piece("HV", x: 0, end: 584, row: 1),
            piece("Toolbar", x: 100, row: 2), piece("LAT", x: 0, end: 578, row: 2), piece("Close", x: 100, row: 3),
        ]
        #expect(ShortcutFinder.shortcuts(in: menu) == [1, 3, 5])
        // The values of settings are no shortcuts.
        let settings = [
            piece("Wi-Fi", x: 100, row: 0), piece("On", x: 0, end: 580, row: 0), piece("Bluetooth", x: 100, row: 1), piece("Off", x: 0, end: 580, row: 1),
        ]
        #expect(ShortcutFinder.shortcuts(in: settings).isEmpty)
        // Neither is what stands alone.
        #expect(ShortcutFinder.shortcuts(in: [piece("HV", x: 100, row: 0)]).isEmpty)
    }
}
