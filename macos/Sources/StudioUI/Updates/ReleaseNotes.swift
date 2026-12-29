import Foundation

/// Release notes, taken apart into what the update window shows. They come from the network, so nothing in them is
/// loaded, and only links to secure pages can be opened.
nonisolated enum ReleaseNotes {
    enum Block: Equatable, Sendable {
        case heading(level: Int, text: String)
        case paragraph(String)
        /// `marker` is a bullet or a number.
        case item(marker: String, depth: Int, text: String)
        case code(String)
    }

    /// Headings of the parts that say the same in another language.
    private static let languages = ["zh-Hant": "繁體中文", "zh-Hans": "简体中文", "en": "English", "ja": "日本語"]
    private static let longest = 20_000
    private static let deepest = 3

    static func blocks(from markdown: String) -> [Block] {
        var reader = Reader()
        for line in cleaned(markdown).split(separator: "\n", omittingEmptySubsequences: false) { reader.read(line) }
        return reader.finish()
    }

    /// Only the part in the given language, or else the English one, when the notes have a part for each.
    static func blocks(from markdown: String, in language: String) -> [Block] {
        let blocks = blocks(from: markdown)
        func start(of language: String) -> Int? {
            blocks.firstIndex { if case .heading(_, let text) = $0 { text == languages[language] } else { false } }
        }
        guard let start = start(of: language) ?? start(of: "en") else { return blocks }
        let part = blocks[(start + 1)...]
        let end = part.firstIndex {
            if case .heading(_, let text) = $0 { languages.values.contains(text) } else { false }
        }
        return Array(part[..<(end ?? part.endIndex)])
    }

    /// Emphasis, code and links within a block.
    static func inline(_ text: String) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(
            interpretedSyntax: .inlineOnlyPreservingWhitespace, failurePolicy: .returnPartiallyParsedIfPossible)
        guard let parsed = try? AttributedString(markdown: text, options: options)
        else { return AttributedString(text) }
        var result = AttributedString()
        for run in parsed.runs where run.inlinePresentationIntent?.contains(.inlineHTML) != true {
            var part = AttributedString(parsed[run.range])
            if let link = run.link, !isSafe(link) { part.link = nil }
            result.append(part)
        }
        return result
    }

    static func isSafe(_ link: URL) -> Bool { link.scheme?.lowercased() == "https" && link.host()?.isEmpty == false }

    /// Without comments and pictures, and never endless.
    private static func cleaned(_ markdown: String) -> String {
        String(markdown.prefix(longest))
            .replacing("\r\n", with: "\n")
            .replacing(/<!--.*?(-->|$)/.dotMatchesNewlines(), with: "")
            .replacing(/!\[[^\]]*\]\([^)]*\)/, with: "")
    }

    private struct Reader {
        private var blocks: [Block] = []
        private var paragraph: [String] = []
        private var item: (marker: String, depth: Int, text: String)?
        private var code: [String]?

        mutating func read(_ line: Substring) {
            var text = line.trimmingCharacters(in: .whitespaces)
            if code == nil, text.hasPrefix(">") { text = text.dropFirst().trimmingCharacters(in: .whitespaces) }
            if text.hasPrefix("```") {
                if let code { blocks.append(.code(code.joined(separator: "\n"))) } else { flush() }
                code = code == nil ? [] : nil
            } else if code != nil {
                code?.append(String(line))
            } else if text.isEmpty || Self.isRule(text) {
                flush()
            } else if let heading = Self.heading(text) {
                flush()
                blocks.append(heading)
            } else if let next = Self.item(line, text) {
                flush()
                item = next
            } else if item != nil {
                item?.text += " " + text
            } else {
                paragraph.append(text)
            }
        }

        mutating func finish() -> [Block] {
            if let code { blocks.append(.code(code.joined(separator: "\n"))) }
            flush()
            return blocks
        }

        private mutating func flush() {
            // GitHub keeps the line breaks of a paragraph.
            if !paragraph.isEmpty { blocks.append(.paragraph(paragraph.joined(separator: "\n"))) }
            if let item { blocks.append(.item(marker: item.marker, depth: item.depth, text: item.text)) }
            paragraph = []
            item = nil
        }

        private static func isRule(_ text: String) -> Bool {
            text.count >= 3 && Set(text).count == 1 && "-*_=".contains(text.first!)
        }

        private static func heading(_ text: String) -> Block? {
            guard let match = text.wholeMatch(of: /(#{1,6})\s+(.+?)(\s+#+)?/) else { return nil }
            return .heading(level: match.1.count, text: String(match.2))
        }

        private static func item(_ line: Substring, _ text: String) -> (marker: String, depth: Int, text: String)? {
            guard let match = text.wholeMatch(of: /([-*+]|\d{1,3}[.)])\s+(.+)/) else { return nil }
            let indent = line.prefix { $0.isWhitespace }.reduce(0) { $0 + ($1 == "\t" ? 4 : 1) }
            let marker = match.1.first?.isNumber == true ? "\(match.1.dropLast())." : "•"
            return (marker, min(indent / 2, ReleaseNotes.deepest), String(match.2))
        }
    }
}
