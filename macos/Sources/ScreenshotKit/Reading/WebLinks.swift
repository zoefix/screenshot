import Foundation

/// Finds the addresses of web pages in a text. Others can make apps do things, so they stay nothing but text.
public enum WebLinks {
    public struct Link: Equatable, Sendable {
        /// In UTF-16 units.
        public let range: Range<Int>
        public let url: URL
    }

    private static let openings = ["https://", "http://", "www."]
    /// More than these stand at the end of an address only because the sentence goes on.
    private static let endings = CharacterSet(charactersIn: ".,;:!?'\"”’…*>")

    public static func links(in text: String) -> [Link] {
        var links: [Link] = [], start = text.startIndex
        while start < text.endIndex {
            guard let opening = openings.compactMap({ text.range(of: $0, options: .caseInsensitive, range: start..<text.endIndex) })
                .min(by: { $0.lowerBound < $1.lowerBound }) else { break }
            let end = text[opening.lowerBound...].firstIndex { !isPartOfAddress($0) } ?? text.endIndex
            start = max(end, opening.upperBound)
            let address = trimmed(text[opening.lowerBound..<end])
            guard let url = url(of: String(address)) else { continue }
            links.append(Link(range: address.startIndex.utf16Offset(in: text)..<address.endIndex.utf16Offset(in: text), url: url))
        }
        return links
    }

    /// The page that a text leads to when it is nothing but an address.
    public static func url(of address: String) -> URL? {
        let isShort = address.lowercased().hasPrefix("www.")
        guard let url = URL(string: isShort ? "https://" + address : address), let scheme = url.scheme?.lowercased(),
              ["http", "https"].contains(scheme), let host = url.host(), !host.isEmpty, !isShort || host.contains(".") && host.count > 4
        else { return nil }
        return url
    }

    /// Chinese and Japanese go on right after an address, without a space.
    private static func isPartOfAddress(_ letter: Character) -> Bool {
        guard let value = letter.unicodeScalars.first?.value else { return false }
        return value > 0x20 && value < 0x7F && !"<>\"{}|\\^`".contains(letter)
    }

    private static func trimmed(_ address: Substring) -> Substring {
        var address = address
        while let last = address.last {
            let isUnopened = last == ")" && address.count { $0 == "(" } < address.count { $0 == ")" }
                || last == "]" && !address.contains("[")
            guard isUnopened || last.unicodeScalars.allSatisfy(endings.contains) else { break }
            address.removeLast()
        }
        return address
    }
}
