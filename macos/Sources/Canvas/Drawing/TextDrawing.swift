import AppKit
import ScreenshotCore

/// Lays out the text of marks the same way everywhere: while typing, on screen and in the finished image.
nonisolated enum TextDrawing {
    private static let options: NSString.DrawingOptions = [.usesLineFragmentOrigin, .usesFontLeading]

    static func attributes(size: CGFloat, color: UInt32, alignment: MarkAlignment) -> [NSAttributedString.Key: Any] {
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = alignment.system
        paragraph.lineBreakMode = .byClipping
        return [
            .font: NSFont.systemFont(ofSize: size, weight: .semibold), .foregroundColor: NSColor(cgColor: .mark(color)) ?? .white,
            .paragraphStyle: paragraph,
        ]
    }

    /// The room a text takes in points. Lines break only where the user has broken them.
    static func measure(_ text: String, size: CGFloat) -> CGSize {
        // An empty last line has a height, too.
        let shown = text.isEmpty || text.hasSuffix("\n") ? text + " " : text
        let string = NSAttributedString(string: shown, attributes: attributes(size: size, color: 0, alignment: .leading))
        let room = CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        let bounds = string.boundingRect(with: room, options: options, context: nil)
        return CGSize(width: ceil(bounds.width) + 1, height: ceil(bounds.height))
    }

    /// Draws into the current graphics context, which has to be flipped.
    static func draw(_ text: String, in area: CGRect, size: CGFloat, color: UInt32, alignment: MarkAlignment) {
        NSAttributedString(string: text, attributes: attributes(size: size, color: color, alignment: alignment))
            .draw(with: area, options: options, context: nil)
    }
}

nonisolated extension MarkAlignment {
    var system: NSTextAlignment {
        switch self {
        case .leading: .left
        case .center: .center
        case .trailing: .right
        }
    }
}
