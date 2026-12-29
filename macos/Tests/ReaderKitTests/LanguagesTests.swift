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

    private func choice(of wanted: [String] = [], preferred: [String] = []) -> [Locale.Language] {
        Languages.choice(of: wanted, preferred: preferred, supported: supported)
    }

    @Test func thoseThatReadEnglishAsWellComeFirst() {
        #expect(choice(preferred: ["en-TW", "zh-TW"])
            == Self.languages("zh-Hant", "en-US", "zh-Hans", "ja-JP", "ko-KR"))
        #expect(choice(preferred: ["ja-JP", "en-JP", "fr-FR"])
            == Self.languages("ja-JP", "en-US", "fr-FR", "zh-Hant", "zh-Hans", "ko-KR"))
        #expect(choice(preferred: ["yue-Hant-HK"])
            == Self.languages("yue-Hant", "en-US", "zh-Hant", "zh-Hans", "ja-JP", "ko-KR"))
    }

    @Test func otherwiseTheOrderIsThatOfTheSystem() {
        #expect(choice(preferred: ["en-GB", "ru-RU"])
            == Self.languages("en-US", "ru-RU", "zh-Hant", "zh-Hans", "ja-JP", "ko-KR"))
        #expect(choice(preferred: ["tlh", "pt-PT"])
            == Self.languages("pt-BR", "en-US", "zh-Hant", "zh-Hans", "ja-JP", "ko-KR"))
    }

    @Test func aJobMayDecide() {
        #expect(choice(of: ["ko", "en", "ko-KR"], preferred: ["zh-TW"]) == Self.languages("ko-KR", "en-US"))
        // Nothing that Vision knows.
        #expect(choice(of: ["tlh"], preferred: ["de"]).first == Locale.Language(identifier: "de-DE"))
    }
}
