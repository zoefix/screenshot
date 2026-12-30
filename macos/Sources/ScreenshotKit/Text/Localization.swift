import Foundation

/// The text for `key` in the app's language, from `spec/strings`.
public func L(_ key: String) -> String { Localization.text(key) }

/// The same with `%@` and `%d` filled in.
public func L(_ key: String, _ arguments: any CVarArg...) -> String {
    String(format: Localization.text(key), locale: .current, arguments: arguments)
}

public enum Localization {
    /// All processes read the texts of the outer app, so they exist once.
    private static let bundle = language(chosen: Preferences.shared[Key.language])

    static func text(_ key: String) -> String {
        bundle.localizedString(forKey: key, value: key, table: nil)
    }

    /// Identifier of the language in use, such as `zh-Hant`.
    public static var current: String {
        bundle.preferredLocalizations.first ?? bundle.bundleURL.deletingPathExtension().lastPathComponent
    }

    /// For lists, numbers and names in that language.
    public static var locale: Locale { Locale(identifier: current) }

    private static func language(chosen: AppLanguage) -> Bundle {
        let app = AppIdentity.appBundle
        guard chosen != .system, let path = app.path(forResource: chosen.rawValue, ofType: "lproj") else { return app }
        return Bundle(path: path) ?? app
    }
}
