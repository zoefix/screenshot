import Foundation

/// Words that the user wants to have translated in a certain way, or not at all. Stored as JSON.
public struct Glossary: Codable, Sendable, Equatable {
    public struct Entry: Codable, Sendable, Hashable, Identifiable {
        public var word: String
        /// Nil keeps the word as it is.
        public var translation: String?

        public var id: String { word }

        public init(word: String, translation: String? = nil) {
            self.word = word
            self.translation = translation
        }
    }

    /// Every one of them goes to the model with each request.
    public static let limit = 200
    /// In characters, of a word and of its translation.
    public static let longest = 80

    /// In the order they were added.
    public private(set) var entries: [Entry] = []

    public init(_ entries: [Entry] = []) { entries.forEach { set($0) } }

    /// Adds a word, or changes what was said about it. Returns whether there was room and something to add.
    @discardableResult
    public mutating func set(_ entry: Entry) -> Bool {
        let word = Self.clean(entry.word), translation = entry.translation.map(Self.clean)
        guard !word.isEmpty else { return false }
        let new = Entry(word: word, translation: translation?.isEmpty == false && translation != word ? translation : nil)
        if let index = entries.firstIndex(where: { $0.word.caseInsensitiveCompare(word) == .orderedSame }) {
            entries[index] = new
        } else {
            guard entries.count < Self.limit else { return false }
            entries.append(new)
        }
        return true
    }

    public mutating func remove(_ word: String) { entries.removeAll { $0.word == word } }

    private static func clean(_ text: String) -> String {
        let words = text.split(whereSeparator: { $0.isWhitespace || $0.isNewline }).joined(separator: " ")
        return String(words.prefix(longest))
    }

    // A list, so that people can read and change it with the tools of the system.
    public init(from decoder: any Decoder) throws { self.init(try decoder.singleValueContainer().decode([Entry].self)) }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(entries)
    }
}

extension Glossary: PreferenceValue {
    public static func read(_ object: Any) -> Glossary? {
        guard let text = object as? String, text.utf8.count <= 1 << 20 else { return nil }
        return try? JSONDecoder().decode(Glossary.self, from: Data(text.utf8))
    }

    public var stored: Any? { (try? JSONEncoder().encode(self)).map { String(decoding: $0, as: UTF8.self) } }
}
