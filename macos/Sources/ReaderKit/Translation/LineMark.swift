/// What stands in front of a text without being a part of it: the bullet or the number of an item, the sign of a comment in a program.
/// It is the same in every language, so it stays on the screen as it is.
enum LineMark {
    private static let bullets = "•‣◦▪▫·∙⁃・･√①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳"
    /// These are symbols as well, but belong to the word behind them.
    private static let wordy = "©®™℗℃℉№℡℮"
    /// These mark something only when there is a space behind them.
    private static let dashes: Set<Character> = ["-", "–", "—", "*", "+"]
    /// The longer ones come first.
    private static let comments = ["<!--", "///", "/**", "//", "/*", "--"]

    /// How many characters it takes together with the space behind it. 0 when there is none, or nothing else.
    static func length(in text: String) -> Int {
        guard let (count, needsSpace) = mark(in: text) else { return 0 }
        let rest = text.dropFirst(count), item = rest.drop(while: \.isWhitespace)
        // Chinese and Japanese go on right behind it.
        guard let first = item.first, !needsSpace || item.count < rest.count || first.isDense else { return 0 }
        return text.count - item.count
    }

    /// Whether a text behind some code is a comment on it.
    static func isComment(_ text: Substring) -> Bool {
        comments.contains { text.hasPrefix($0) } || text.hasPrefix("# ")
    }

    private static func mark(in text: String) -> (length: Int, needsSpace: Bool)? {
        guard let first = text.first else { return nil }
        if let comment = comments.first(where: { text.hasPrefix($0) }) { return (comment.count, comment == "--") }
        if first == "#" { return (text.prefix { $0 == "#" }.count, true) }
        if bullets.contains(first) { return (1, false) }
        // Ticks, stars, hearts and emoji. Reading takes some icons for one of them, too.
        let pictures = text.prefix(while: isPicture).count
        if pictures > 0 { return (pictures, false) }
        if dashes.contains(first) { return (1, true) }
        return numberedComment(in: text) ?? number(in: text)
    }

    private static func isPicture(_ letter: Character) -> Bool {
        guard let scalar = letter.unicodeScalars.first, scalar.properties.generalCategory == .otherSymbol else { return false }
        // Chinese and Japanese have words in a circle or a box, such as ㈱.
        return !wordy.contains(letter) && !(0x3200...0x33FF).contains(scalar.value) && !(0x1F100...0x1F2FF).contains(scalar.value)
    }

    /// "12 // ", where a program is shown with the numbers of its lines.
    private static func numberedComment(in text: String) -> (length: Int, needsSpace: Bool)? {
        let rest = text.drop { $0.isASCII && $0.isNumber }, sign = rest.drop(while: \.isWhitespace)
        guard rest.count < text.count, sign.count < rest.count, let comment = comments.first(where: { $0 != "--" && sign.hasPrefix($0) })
        else { return nil }
        return (text.count - sign.count + comment.count, false)
    }

    /// "1.", "12)", "(3)" or "a)".
    private static func number(in text: String) -> (length: Int, needsSpace: Bool)? {
        let isEnclosed = text.first == "(" || text.first == "（", inside = text.dropFirst(isEnclosed ? 1 : 0)
        let name = inside.prefix { $0.isASCII && ($0.isNumber || $0.isLetter) }
        let isLetter = name.count == 1 && name.first?.isLetter == true, isNumber = name.count <= 3 && name.allSatisfy(\.isNumber)
        let signs: Set<Character> = isEnclosed ? [")", "）"] : [".", ")", "）", "、", "．"]
        guard !name.isEmpty, isLetter || isNumber, let close = inside.dropFirst(name.count).first, signs.contains(close) else { return nil }
        return (name.count + (isEnclosed ? 2 : 1), close.isASCII)
    }
}
