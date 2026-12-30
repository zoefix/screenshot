import Foundation

/// The text for `key` in the app's language, from `spec/strings`.
public func L(_ key: String) -> String { Localization.text(key) }

/// The same with `%@` and `%d` filled in.
public func L(_ key: String, _ arguments: any CVarArg...) -> String { Localization.filled(Localization.text(key), arguments) }

public enum Localization {
    /// All processes read the texts of the outer app, so they exist once.
    private static let bundle = language(chosen: Preferences.shared[Key.language])

    static func text(_ key: String) -> String {
        bundle.localizedString(forKey: key, value: key, table: nil)
    }

    /// Chinese has a space between its characters and a foreign word, but none where one of its own takes that place.
    static func filled(_ text: String, _ arguments: [any CVarArg]) -> String {
        let marked = arguments.map { argument in (argument as? String).map { "\u{E000}\($0)\u{E001}" } ?? argument }
        var result = "", isArgument = false
        for letter in String(format: text, locale: .current, arguments: marked) {
            switch letter {
            case "\u{E000}": isArgument = true
            case "\u{E001}": isArgument = true
            default:
                // The space before an argument, or the one behind it.
                let isGap = isArgument && result.last == " " && letter.isIdeograph && result.dropLast().last?.isIdeograph == true
                if isGap { result.removeLast() }
                result.append(letter)
                isArgument = isArgument && letter == " "
            }
        }
        return result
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

private extension Character {
    var isIdeograph: Bool { unicodeScalars.first?.properties.isIdeographic == true }
}
