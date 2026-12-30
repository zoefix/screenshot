/// Letters that nobody can tell from those of another writing by their shape. The models of macOS write the C of "Copy" the Cyrillic way
/// now and then, and the slashes and brackets of a program as wide as Chinese characters. Nobody could search for such a word, paste
/// it or translate it.
enum Lookalikes {
    private static let latin: [Character: Character] = [
        "А": "A", "В": "B", "Е": "E", "К": "K", "М": "M", "Н": "H", "О": "O", "Р": "P", "С": "C", "Т": "T", "У": "Y", "Х": "X", "І": "I", "Ј": "J",
        "Ѕ": "S", "а": "a", "е": "e", "о": "o", "р": "p", "с": "c", "у": "y", "х": "x", "і": "i", "ј": "j", "ѕ": "s",
    ]
    private static let cyrillic = Dictionary(uniqueKeysWithValues: latin.map { ($0.value, $0.key) })

    /// The same lines, as whoever wrote them meant them. No text becomes longer or shorter, so everything stays in its place.
    static func resolved(in lines: [SeenLine]) -> [SeenLine] {
        // Only a page with a letter that no other writing has is a Cyrillic one.
        let isCyrillic = lines.contains { $0.text.contains { $0.isCyrillic && latin[$0] == nil } }
        return lines.map { line in
            let text = zeros(in: narrowed(words(of: line.text, isCyrillic: isCyrillic)))
            return text == line.text ? line : SeenLine(text: text, area: line.area, confidence: line.confidence, slant: line.slant, words: line.words)
        }
    }

    // MARK: Cyrillic

    private static func words(of text: String, isCyrillic: Bool) -> String {
        guard text.contains(where: \.isCyrillic) else { return text }
        var result = "", rest = text[...]
        while let first = rest.first {
            let word = first.isLetter ? rest.prefix(while: \.isLetter) : rest.prefix(1)
            result += resolved(word, isCyrillic: isCyrillic)
            rest = rest.dropFirst(word.count)
        }
        return result
    }

    /// There are no words in two writings.
    private static func resolved(_ word: Substring, isCyrillic: Bool) -> String {
        let own = word.filter(\.isCyrillic), others = word.filter { $0.isASCII }
        guard !own.isEmpty, own.count + others.count == word.count else { return String(word) }
        let isLatin = own.allSatisfy { latin[$0] != nil }
        if isLatin, !others.isEmpty || !isCyrillic { return String(word.map { latin[$0] ?? $0 }) }
        return others.allSatisfy { cyrillic[$0] != nil } ? String(word.map { cyrillic[$0] ?? $0 }) : String(word)
    }

    // MARK: Zeros

    /// The fonts of programs have a zero with a stroke through it. A capital letter in front of a number stands for its diameter.
    private static func zeros(in text: String) -> String {
        guard text.contains(where: "øØ".contains) else { return text }
        var letters = Array(text)
        for index in letters.indices where "øØ".contains(letters[index]) {
            let before = index > 0 ? letters[index - 1] : " ", last = index > 1 ? letters[index - 2] : " "
            let next = index + 1 < letters.count ? letters[index + 1] : " "
            let isInNumber = before.isNumber || (before == "." && last.isNumber)
            if isInNumber || (next.isNumber && letters[index] == "ø") { letters[index] = "0" }
        }
        return String(letters)
    }

    // MARK: Wide signs

    /// Whoever writes Chinese uses wide signs as well, but nobody begins a comment with one or calls a function with them.
    private static func narrowed(_ text: String) -> String {
        guard text.contains(where: \.isWide) else { return text }
        // Nobody but a programmer ends a line without any Chinese in it with one of these.
        let isProgram = text.contains(where: "｛｝；＝".contains) && !text.contains { $0.isDense && !$0.isWide }
        if isProgram { return String(text.map(\.narrow)) }
        var letters = Array(text)
        for index in letters.indices.dropLast() {
            let pair = (letters[index].narrow, letters[index + 1].narrow)
            let isCall = pair == ("(", ")") && index > 0 && letters[index - 1].isASCII && (letters[index - 1].isLetter || letters[index - 1].isNumber)
            if pair == ("/", "/") || isCall { (letters[index], letters[index + 1]) = pair }
        }
        return String(letters)
    }
}

extension Character {
    fileprivate var isCyrillic: Bool { unicodeScalars.count == 1 && (0x0400...0x04FF).contains(unicodeScalars.first?.value ?? 0) }

    /// A Latin letter or a sign that is as wide as a Chinese character.
    fileprivate var isWide: Bool { (0xFF01...0xFF5E).contains(unicodeScalars.first?.value ?? 0) }

    fileprivate var narrow: Character {
        guard isWide, let value = unicodeScalars.first?.value, let scalar = Unicode.Scalar(value - 0xFEE0) else { return self }
        return Character(scalar)
    }
}
