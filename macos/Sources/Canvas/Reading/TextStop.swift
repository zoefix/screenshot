import CoreGraphics
import Foundation
import ScreenshotKit

/// Something in a picture that Tab goes to: a paragraph, an address in it, or a code.
nonisolated struct TextStop: Equatable {
    let text: String
    /// Of the text of the picture. A code is not part of it.
    var range: Range<Int>?
    var url: URL?
    /// That of a code, in pixels. Where a text is depends on how much of it is selected.
    var area = CGRect.null

    /// In the order in which somebody would read them, the codes at the end.
    static func all(in content: PictureText) -> [TextStop] {
        let links = WebLinks.links(in: content.text)
        var stops: [TextStop] = [], place = content.range.lowerBound
        while place < content.range.upperBound {
            guard let paragraph = content.paragraph(at: place), paragraph.upperBound > place else {
                place += 1
                continue
            }
            let inside = links.filter { paragraph.contains($0.range.lowerBound) }
            if let link = inside.first, link.range == paragraph {
                stops.append(TextStop(text: content[paragraph], range: paragraph, url: link.url))
            } else {
                stops.append(TextStop(text: content[paragraph], range: paragraph))
                stops += inside.map { TextStop(text: content[$0.range], range: $0.range, url: $0.url) }
            }
            place = paragraph.upperBound
        }
        return stops + content.codes.map { TextStop(text: $0.text, url: WebLinks.url(of: $0.text), area: $0.area) }
    }

    /// Long ones without their middle.
    var title: String { text.count > 60 ? String(text.prefix(40)) + "…" + String(text.suffix(18)) : text }
}
