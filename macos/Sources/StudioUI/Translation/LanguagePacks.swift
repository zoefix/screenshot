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
    /// Those that the system is asking the user about, or showing the download of.
    private(set) var ordered: Set<String> = []
    @ObservationIgnored private let source: any LanguagePackSource
    /// Between two looks at a download.
    @ObservationIgnored private let pause: Duration
    /// What the list is about.
    @ObservationIgnored private var target = ""
    @ObservationIgnored private var downloads: [String: Task<Void, Never>] = [:]

    init(source: any LanguagePackSource, pause: Duration = .seconds(3)) {
        self.source = source
        self.pause = pause
    }

    var first: [LanguagePack] { Self.common.compactMap { tag in packs?.first { $0.id == tag } } }
    var others: [LanguagePack] { (packs ?? []).filter { !Self.common.contains($0.id) } }

    func load(into target: String) async {
        self.target = target
        show(await source.packs(into: target), for: target)
    }

    /// The user wants a language. Until it is there, or for ten minutes, this looks again and again.
    func order(_ tag: String, into target: String) {
        ordered.insert(tag)
        downloads[tag]?.cancel()
        downloads[tag] = Task {
            await wait(for: tag, into: target)
            if !Task.isCancelled { ordered.remove(tag) }
        }
    }

    /// Either the language is there, or the user has declined and may want to try again, or has only sent the dialog away: then the system
    /// goes on with the download by itself and tells nobody when it is done.
    func dialogClosed(for tag: String) async {
        await load(into: target)
        ordered.remove(tag)
    }

    private func wait(for tag: String, into target: String) async {
        for _ in 0..<200 where !Task.isCancelled {
            let found = await source.packs(into: target)
            show(found, for: target)
            if found.contains(where: { $0.id == tag && $0.state == .installed }) {
                Announcement.say(TranslationLanguages.name(of: tag) + ": " + L("translation.packs.installed"), waits: true)
                // It may be good for more than what it was ordered for.
                return await load(into: self.target)
            }
            try? await Task.sleep(for: pause)
        }
    }

    /// The user may have chosen another language to translate into since somebody asked.
    private func show(_ found: [LanguagePack], for target: String) {
        if !Task.isCancelled, target == self.target, found != packs { packs = found }
    }
}
