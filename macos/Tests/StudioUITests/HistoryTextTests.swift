import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct HistoryTextTests {
    @Test func everyTextFillsInTheSameValuesInEveryLanguage() throws {
        for (key, translations) in try Texts.load("history") {
            let values = try ["zh-Hant", "en"].map { language in
                let text = try #require(translations[language], "\(key) in \(language)")
                return text.matches(of: /%[@d]/).map { String($0.output) }
            }
            #expect(Set(values).count == 1, "\(key)")
        }
    }

    @Test func everyKindOfCaptureHasAName() throws {
        let texts = try Texts.load("history")
        for kind in CaptureEntry.Kind.allCases { #expect(texts["history.kind.\(kind.rawValue)"] != nil, "\(kind)") }
    }
}
