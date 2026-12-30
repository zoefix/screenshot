import Foundation
import ScreenshotCore

/// The languages to translate into, as the user sees them.
public enum TranslationLanguages {
    /// Each with its name in the language of the app, such as 英文.
    public static func name(of tag: String) -> String {
        Locale(identifier: Localization.current).localizedString(forIdentifier: tag) ?? tag
    }

    /// The one that the user has chosen, or the one the app speaks.
    public static func target(_ preferences: Preferences) -> String {
        offered(preferences[Key.translateTarget]) ?? offered(Localization.current) ?? "en"
    }

    /// For text in the first language. English unless that is the first one.
    public static func second(_ preferences: Preferences) -> String {
        let target = target(preferences)
        if let chosen = offered(preferences[Key.translateSecond]), !isSameLanguage(one: chosen, other: target) { return chosen }
        guard isSameLanguage(one: target, other: "en") else { return "en" }
        let others = Locale.preferredLanguages.lazy.compactMap(offered)
        return others.first { !isSameLanguage(one: $0, other: target) } ?? "ja"
    }

    /// The tag of the same language on the list, if it is there.
    private static func offered(_ tag: String) -> String? {
        guard !tag.isEmpty else { return nil }
        return translationLanguages().first { isSameLanguage(one: $0.tag, other: tag) }?.tag
    }
}
