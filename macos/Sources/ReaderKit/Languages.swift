import Foundation

/// A kind of writing that has a model of its own, and no spaces that would keep it apart from Latin letters.
enum Writing: CaseIterable {
    /// Also Japanese: both share a model.
    case chinese, korean

    /// The one that most of the lines have, if any of them has one.
    init?(in lines: [String]) {
        let korean = lines.count { $0.unicodeScalars.contains(where: \.isKorean) }
        let others = lines.count { $0.contains(where: \.isDense) } - korean
        guard korean > 0 || others > 0 else { return nil }
        self = korean > others ? .korean : .chinese
    }

    fileprivate init?(_ language: Locale.Language) {
        switch language.languageCode?.identifier {
        case "zh", "yue", "ja": self = .chinese
        case "ko": self = .korean
        default: return nil
        }
    }

    fileprivate var tags: [String] {
        switch self {
        case .chinese: ["zh-Hant", "zh-Hans", "ja"]
        case .korean: ["ko"]
        }
    }
}

/// Which languages to look for.
struct Languages {
    /// The most likely ones first.
    let all: [Locale.Language]
    /// What there may be in the middle of other text, although nobody has seen the picture yet.
    let likely: Writing?
    private let supported: [Locale.Language]

    /// Those of a job, or those that are likely with the languages that somebody prefers in the system.
    init(wanted: [String], preferred: [String], supported: [Locale.Language]) {
        self.supported = supported
        let chosen = Self.matches(for: wanted, in: supported), own = Self.matches(for: preferred, in: supported)
        // The first language decides how macOS 26 reads. With one of these in front it reads English as well, but with
        // English in front it takes their characters for Latin letters.
        let dense = Self.matches(for: Writing.allCases.flatMap(\.tags), in: supported)
        let english = Self.matches(for: ["en"], in: supported)
        let first = own.filter { Writing($0) != nil }
        let usual = (first.isEmpty ? Array(dense.prefix(1)) : first) + own + english + dense
        all = chosen.isEmpty ? usual.reduce(into: []) { if !$0.contains($1) { $0.append($1) } } : chosen
        likely = (chosen.isEmpty ? own : chosen).lazy.compactMap(Writing.init).first
    }

    /// For a look at one kind of writing, with English for what is around it.
    func languages(of writing: Writing) -> [Locale.Language] {
        let own = all.filter { Writing($0) == writing }
        return (own.isEmpty ? Self.matches(for: writing.tags, in: supported) : own) + Self.matches(for: ["en"], in: supported)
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

extension Unicode.Scalar {
    /// Whether it belongs to Korean and to nothing else.
    fileprivate var isKorean: Bool {
        switch value {
        case 0x1100...0x11FF, 0x3130...0x318F, 0xAC00...0xD7FF: true
        default: false
        }
    }
}
