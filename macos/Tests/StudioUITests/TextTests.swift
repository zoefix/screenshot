import Foundation
import ScreenshotKit
import Testing
@testable import StudioUI

/// Texts exist once, outside the code. A misspelled key would show up in the interface instead of failing to compile.
@Suite struct TextTests {
    private static let languages = ["zh-Hant", "en"]

    @Test func everyKeyInTheCodeHasAText() throws {
        let texts = try Texts.load(), sources = Texts.repository.appending(path: "macos/Sources/StudioUI")
        let files = try #require(FileManager.default.enumerator(at: sources, includingPropertiesForKeys: nil))
        var found = 0
        for case let file as URL in files where file.pathExtension == "swift" {
            let code = try String(contentsOf: file, encoding: .utf8)
            for match in code.matches(of: /"((?:studio|action|permission|file)\.[A-Za-z.\-]+)"/) {
                found += 1
                #expect(texts[String(match.1)] != nil, "\(match.1) in \(file.lastPathComponent)")
            }
        }
        #expect(found > 100)
    }

    @Test func everyChoiceHasAText() throws {
        let texts = try Texts.load()
        var keys = SettingsPane.allCases.map { "studio.pane.\($0.rawValue)" }
        keys += AppLanguage.allCases.map { "studio.language.\($0.rawValue)" }
        keys += ThumbnailSide.allCases.map { "studio.general.thumbnail.\($0.rawValue)" }
        keys += ShortcutSlot.allCases.map { "studio.shortcut.\($0.rawValue)" }
        keys += FileNameToken.allCases.map { "studio.token.\($0.rawValue)" }
        keys += OutputStyle.allCases.flatMap { ["studio.style.\($0.rawValue)", "studio.style.\($0.rawValue).note"] }
        keys += ShadowChoice.allCases.map { "studio.shadow.\($0.rawValue)" }
        keys += BackdropChoice.allCases.map { "studio.backdrop.\($0.rawValue)" }
        keys += ImageScale.allCases.map { "studio.scale.\($0.rawValue)" }
        keys += ColorProfile.allCases.map { "studio.colors.\($0.rawValue)" }
        for key in keys { #expect(texts[key] != nil, "\(key)") }
    }

    /// All but one are the same in every language.
    @Test func ratiosAreWrittenAsPeopleWriteThem() {
        for ratio in OutputRatio.allCases where ratio != .free {
            let parts = ratio.rawValue.split(separator: ":").compactMap { Double($0) }
            #expect(parts.count == 2 && ratio.value == parts[0] / parts[1], "\(ratio.rawValue)")
        }
    }

    @Test func everyFailureHasAText() throws {
        let texts = try Texts.load("update")
        for failure in UpdateFailure.allCases { #expect(texts["update.failed.\(failure.rawValue)"] != nil) }
    }

    @Test func translationsFillInTheSameValues() throws {
        for (key, translations) in try Texts.load("studio") {
            let values = try Self.languages.map { language in
                let text = try #require(translations[language], "\(key) in \(language)")
                return text.matches(of: /%[@d%]/).map { String($0.output) }
            }
            #expect(Set(values).count == 1, "\(key)")
        }
    }
}
