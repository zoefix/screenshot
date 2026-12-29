import Foundation

/// Which languages to look for, the most likely ones first.
enum Languages {
    /// The first language decides how Vision reads. With one of these in front it reads English as well, but with
    /// English in front it takes their characters for Latin letters.
    private static let dense = ["zh-Hant", "zh-Hans", "ja", "ko"]

    /// Those of a job, or those that are likely with the languages that somebody prefers in the system.
    static func choice(of wanted: [String], preferred: [String], supported: [Locale.Language]) -> [Locale.Language] {
        let chosen = matches(for: wanted, in: supported)
        guard chosen.isEmpty else { return chosen }
        return matches(for: preferred.filter(isDense) + preferred + ["en"] + dense, in: supported)
    }

    private static func isDense(_ tag: String) -> Bool {
        ["zh", "yue", "ja", "ko"].contains(Locale.Language(identifier: tag).languageCode?.identifier)
    }

    /// Each of them once. `zh-TW` stands for Traditional Chinese, although it does not say so.
    private static func matches(for tags: [String], in supported: [Locale.Language]) -> [Locale.Language] {
        var result: [Locale.Language] = []
        for tag in tags {
            let language = Locale.Language(identifier: tag)
            let candidates = supported.filter {
                $0.languageCode == language.languageCode && $0.script == language.script
            }
            let match = candidates.first { $0.region == language.region } ?? candidates.first
            if let match, !result.contains(match) { result.append(match) }
        }
        return result
    }
}
