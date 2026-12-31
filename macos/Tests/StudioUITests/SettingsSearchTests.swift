import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct SettingsSearchTests {
    private let texts: [String: [String: String]]

    init() throws { texts = try Texts.load() }

    private func panes(for query: String, in language: String = "zh-Hant") -> [SettingsPane] {
        matches(for: query, in: language).map(\.pane)
    }

    private func matches(for query: String, in language: String) -> [SettingsSearch.Match] {
        SettingsSearch.matches(for: query) { texts[$0]?[language] ?? $0 }
    }

    @Test(arguments: ["", "  ", "\n"]) func showsEverythingWithoutAQuery(query: String) {
        #expect(panes(for: query) == SettingsPane.allCases)
        #expect(matches(for: query, in: "en").allSatisfy { $0.settings.isEmpty })
    }

    @Test func findsSettingsInsideThePanes() {
        #expect(panes(for: "陰影") == [.style] && panes(for: "留白") == [.style] && panes(for: "padding", in: "en") == [.style])
        // Some agents want that as well.
        #expect(panes(for: "登入").first == .general)
        #expect(panes(for: "檔名") == [.capture])
        #expect(panes(for: "pointer", in: "en").contains(.capture))
    }

    @Test func findsPanesByTheirName() {
        let found = matches(for: "關於", in: "zh-Hant")
        #expect(found == [SettingsSearch.Match(pane: .about, settings: [])])
    }

    @Test func ignoresCaseAndKnowsNames() {
        #expect(panes(for: "avif") == [.style])
        #expect(panes(for: "hdr").contains(.capture) == Machine.capturesLight, "nobody finds what this Mac does not have")
        #expect(panes(for: "OKlch") == [.capture])
        #expect(panes(for: "github").contains(.about))
        #expect(panes(for: "16:9") == [.style] && panes(for: "浮水印") == [.style] && panes(for: "presets", in: "en") == [.style])
    }

    @Test func allWordsHaveToMatch() {
        #expect(panes(for: "圓角 系統") == [.style])
        #expect(panes(for: "圓角 檔名").isEmpty)
    }

    @Test func saysWhichSettingsMatched() {
        let style = matches(for: "shadow", in: "en").first { $0.pane == .style }
        #expect(style?.settings == ["Shadow", "Padding"])
    }

    @Test func findsNothingForNonsense() {
        #expect(panes(for: "qqqq").isEmpty)
    }

    @Test func everyEntryHasAText() {
        for entry in SettingsPane.allCases.flatMap(SettingsSearch.entries) {
            for key in [entry.name] + entry.texts { #expect(texts[key] != nil, "\(key)") }
        }
    }
}
