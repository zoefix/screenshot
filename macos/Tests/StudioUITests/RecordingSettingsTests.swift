import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct RecordingSettingsTests {
    private let texts: [String: [String: String]]

    init() throws { texts = try Texts.load() }

    private func panes(for query: String, in language: String = "zh-Hant") -> [SettingsPane] {
        SettingsSearch.matches(for: query) { texts[$0]?[language] ?? $0 }.map(\.pane)
    }

    @Test func whatIsNewCanBeFound() {
        #expect(panes(for: "相機") == [.recording, .privacy] && panes(for: "回溯") == [.recording])
        #expect(panes(for: "輸入監控") == [.privacy] && panes(for: "按鍵 快捷鍵").contains(.recording))
        #expect(panes(for: "replay", in: "en").contains(.recording) && panes(for: "camera", in: "en") == [.recording, .privacy])
    }

    @Test func everyChoiceHasAText() {
        var keys = ShownKeys.allCases.flatMap { ["record.keys.\($0.rawValue)", "studio.recording.keys.\($0.rawValue)"] }
        keys += ["record.keys.shortcuts.note", "record.keys.all.note", "studio.shortcut.replay"]
        keys += CameraShape.allCases.map { "record.camera.shape.\($0.rawValue)" }
        keys += CameraCorner.allCases.map { "record.camera.corner.\($0.rawValue)" }
        for key in keys { #expect(texts[key]?["zh-Hant"] != nil && texts[key]?["en"] != nil, "\(key)") }
    }
}
