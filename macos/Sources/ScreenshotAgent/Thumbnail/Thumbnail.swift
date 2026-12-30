import AppKit
import Export
import ScreenshotKit

struct Thumbnail: Identifiable {
    let id = UUID()
    var image: Bitmap
    /// Points.
    var size: CGSize
    /// The full image, ready to be dragged or copied.
    var file: URL
    /// The same as the user would save it, if it has something that the other one cannot hold: what is brighter than white.
    var brightFile: URL?
    var savedFile: URL?
    var context: FileSaver.Context
    var settings: ExportSettings
    /// Where on the desktop it was taken.
    var origin: CGRect
    /// The capture behind it, from which it can be pinned, read, translated and changed.
    var capture: String?
    /// How long it is, if it is a movie.
    var movieSeconds: Double?

    /// What has happened, for those who do not see it arrive. What is not in the user's folder is on the clipboard.
    var words: String { L(movieSeconds != nil ? "record.saved" : savedFile != nil ? "thumbnail.saved" : "thumbnail.copied") }
}

nonisolated enum ThumbnailLayout {
    static let limit = CGSize(width: 260, height: 180)
    static let pixelLimit = CGSize(width: 520, height: 360)
    /// Room for the shadow inside the panel.
    static let shadow: CGFloat = 40
    static let gap: CGFloat = 14
    static let edge: CGFloat = 20
    static let most = 4

    static func size(for content: CGSize) -> CGSize {
        let factor = min(limit.width / max(content.width, 1), limit.height / max(content.height, 1), 1)
        // Buttons need room even on a tiny image.
        return CGSize(width: max(120, (content.width * factor).rounded()), height: max(84, (content.height * factor).rounded()))
    }

    /// Whether there is room for the buttons in the corners. The context menu has all of them in any case.
    static func hasCorners(_ size: CGSize) -> Bool { size.width >= 190 && size.height >= 120 }

    /// Frames from the newest at the bottom upwards, in screen coordinates (y growing up). What does not fit is left out.
    static func frames(for sizes: [CGSize], in area: CGRect, onRight: Bool) -> [CGRect] {
        var frames: [CGRect] = [], y = area.minY + edge
        for size in sizes.prefix(most) {
            guard y + size.height <= area.maxY - edge else { break }
            let x = onRight ? area.maxX - edge - size.width : area.minX + edge
            frames.append(CGRect(origin: CGPoint(x: x, y: y), size: size))
            y += size.height + gap
        }
        return frames
    }
}
