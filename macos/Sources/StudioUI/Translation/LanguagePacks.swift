import Foundation
import Observation
import ScreenshotCore
import ScreenshotKit
import Translation

/// Whether this Mac can translate from a language.
nonisolated struct LanguagePack: Identifiable, Equatable, Sendable {
    enum State: Sendable { case installed, missing }

    /// BCP 47.
    let id: String
    var state: State
}

/// Knows which languages of the system there are for translations into another one.
nonisolated protocol LanguagePackSource: Sendable {
    func packs(into target: String) async -> [LanguagePack]
}

nonisolated struct SystemLanguagePacks: LanguagePackSource {
    @concurrent
    func packs(into target: String) async -> [LanguagePack] {
        let availability = LanguageAvailability(), wanted = Locale.Language(identifier: target)
        var packs: [LanguagePack] = []
        for language in translationLanguages() where !isSameLanguage(one: language.tag, other: target) {
            switch await availability.status(from: Locale.Language(identifier: language.tag), to: wanted) {
            case .installed: packs.append(LanguagePack(id: language.tag, state: .installed))
            case .supported: packs.append(LanguagePack(id: language.tag, state: .missing))
            // The other way of writing Chinese is among them: that is a matter of words that come with the app.
            default: break
            }
        }
        return packs
    }
}

/// The languages in the settings, those that most people need first.
@Observable
final class LanguagePacks {
    private static let common = ["en", "ja", "ko", "zh-Hant", "zh-Hans"]

    /// Nil until the system has answered.
    private(set) var packs: [LanguagePack]?
    @ObservationIgnored private let source: any LanguagePackSource

    init(source: any LanguagePackSource) { self.source = source }

    var first: [LanguagePack] { Self.common.compactMap { tag in packs?.first { $0.id == tag } } }
    var others: [LanguagePack] { (packs ?? []).filter { !Self.common.contains($0.id) } }

    func load(into target: String) async {
        let found = await source.packs(into: target)
        if !Task.isCancelled, found != packs { packs = found }
    }

    /// The system goes on with a download by itself and tells nobody when it is done.
    func wait(for tag: String, into target: String) async {
        for _ in 0..<200 where !Task.isCancelled {
            await load(into: target)
            if packs?.first(where: { $0.id == tag })?.state == .installed { return }
            try? await Task.sleep(for: .seconds(3))
        }
    }
}
