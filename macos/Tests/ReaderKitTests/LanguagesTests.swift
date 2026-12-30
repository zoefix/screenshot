import Foundation
import Testing
@testable import ReaderKit

@Suite struct LanguagesTests {
    /// Some of those that Vision knows.
    private let supported = Self.languages(
        "en-US", "fr-FR", "de-DE", "pt-BR", "zh-Hans", "zh-Hant", "yue-Hans", "yue-Hant", "ko-KR", "ja-JP", "ru-RU")

    private static func languages(_ tags: String...) -> [Locale.Language] {
        tags.map { Locale.Language(identifier: $0) }
    }

    private func choice(of wanted: [String] = [], preferred: [String] = []) -> Languages {
        Languages(wanted: wanted, preferred: preferred, supported: supported)
    }

    @Test func thoseThatReadEnglishAsWellComeFirst() {
        #expect(choice(preferred: ["en-TW", "zh-TW"]).all
            == Self.languages("zh-Hant", "en-US", "zh-Hans", "ja-JP", "ko-KR"))
        #expect(choice(preferred: ["ja-JP", "en-JP", "fr-FR"]).all
            == Self.languages("ja-JP", "en-US", "fr-FR", "zh-Hant", "zh-Hans", "ko-KR"))
        #expect(choice(preferred: ["yue-Hant-HK"]).all
            == Self.languages("yue-Hant", "en-US", "zh-Hant", "zh-Hans", "ja-JP", "ko-KR"))
        // Also for somebody who has none of them.
        #expect(choice(preferred: ["en-GB", "ru-RU"]).all
            == Self.languages("zh-Hant", "en-US", "ru-RU", "zh-Hans", "ja-JP", "ko-KR"))
        #expect(choice(preferred: ["tlh", "pt-PT"]).all
            == Self.languages("zh-Hant", "pt-BR", "en-US", "zh-Hans", "ja-JP", "ko-KR"))
    }

    @Test func aJobMayDecide() {
        let korean = choice(of: ["ko", "en", "ko-KR"], preferred: ["zh-TW"])
        #expect(korean.all == Self.languages("ko-KR", "en-US") && korean.likely == .korean)
        // Nothing that Vision knows.
        #expect(choice(of: ["tlh"], preferred: ["de"]).all.contains(Locale.Language(identifier: "de-DE")))
    }

    @Test func aSecondLookIsForTheWritingThatIsLikely() {
        #expect(choice(preferred: ["en-TW", "zh-TW"]).likely == .chinese)
        #expect(choice(preferred: ["ja-JP", "ko-KR"]).likely == .chinese)
        #expect(choice(preferred: ["ko-KR", "ja-JP"]).likely == .korean)
        #expect(choice(preferred: ["en-US", "de-DE"]).likely == nil)

        let languages = choice(preferred: ["en-JP", "ja-JP"])
        #expect(languages.languages(of: .chinese) == Self.languages("ja-JP", "zh-Hant", "zh-Hans", "en-US"))
        #expect(languages.languages(of: .korean) == Self.languages("ko-KR", "en-US"))
        // A job that asks for English only can still find Korean.
        #expect(choice(of: ["en"]).languages(of: .korean) == Self.languages("ko-KR", "en-US"))
    }

    @Test func thePictureTellsWhatElseThereIs() {
        #expect(Writing(in: ["Settings", "Open the window"]) == nil)
        #expect(Writing(in: ["Settings", "設定を開く", "Finder"]) == .chinese)
        #expect(Writing(in: ["설정", "Settings"]) == .korean)
        #expect(Writing(in: ["설정", "設定", "视窗"]) == .chinese)
    }
}
