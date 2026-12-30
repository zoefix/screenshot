import AppKit
import ScreenshotCore
import ScreenshotKit

/// The languages to translate into, with those on top that the user has chosen before.
enum LanguageMenu {
    private static let key = PreferenceKey("translate.recent", "")
    private static let most = 4

    /// Puts a language on top for the next time.
    static func remember(_ tag: String, _ preferences: Preferences) {
        let others = stored(preferences).filter { !isSameLanguage(one: $0, other: tag) }
        preferences[key] = ([tag] + others).prefix(most).joined(separator: "\n")
    }

    /// Those that were chosen last, and the two from the settings as long as there are not enough of them.
    static func recent(_ preferences: Preferences) -> [String] {
        var tags: [String] = []
        for tag in stored(preferences) + [TranslationLanguages.target(preferences), TranslationLanguages.second(preferences)] {
            if tags.count < most, !tags.contains(where: { isSameLanguage(one: $0, other: tag) }) { tags.append(tag) }
        }
        return tags
    }

    static func items(current: String, _ preferences: Preferences, onChoose: @escaping @MainActor (String) -> Void) -> [NSMenuItem] {
        let recent = recent(preferences)
        let others = translationLanguages().map(\.tag).filter { tag in !recent.contains { isSameLanguage(one: $0, other: tag) } }
        func item(_ tag: String) -> NSMenuItem {
            NSMenuItem(TranslationLanguages.name(of: tag), isOn: isSameLanguage(one: tag, other: current)) { onChoose(tag) }
        }
        return recent.map(item) + [NSMenuItem.separator()] + others.map(item)
    }

    /// Only what is still on offer.
    private static func stored(_ preferences: Preferences) -> [String] {
        let known = translationLanguages().map(\.tag)
        return preferences[key].split(whereSeparator: \.isNewline).map(String.init).filter(known.contains)
    }
}
