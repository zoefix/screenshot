import AppKit
import Export
import ScreenshotCore
import ScreenshotKit

/// The picture behind an image as windows show it. Loaded only where it is shown, because reading the one on the desktop may need the
/// user's consent.
nonisolated struct BackdropPicture: Equatable, Sendable {
    /// Pixels. Enough for the largest preview.
    private static let size = (width: 1100, height: 700)

    let bitmap: Bitmap
    let image: CGImage

    /// Nil when the backdrop is made of colors, or when its picture cannot be read.
    @MainActor
    static func load(_ backdrop: Backdrop?) async -> BackdropPicture? {
        guard let backdrop, let bitmap = await Self.bitmap(of: backdrop, covering: size), let image = bitmap.image() else { return nil }
        return BackdropPicture(bitmap: bitmap, image: image)
    }

    /// No larger than a swatch. Nil when there is no picture with this identifier.
    @MainActor
    static func thumbnail(of id: String) async -> CGImage? { await bitmap(of: .picture(id), covering: (width: 56, height: 40))?.image() }

    @MainActor
    private static func bitmap(of backdrop: Backdrop, covering size: (width: Int, height: Int)) async -> Bitmap? {
        guard backdrop.isPicture, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let display = NSScreen.main?.displayID ?? CGMainDisplayID()
        return await Wallpaper.picture(for: backdrop, on: display, covering: size, colorSpace: sRGB)
    }

    static func == (one: BackdropPicture, other: BackdropPicture) -> Bool { one.bitmap === other.bitmap }
}

nonisolated extension OutputLook {
    /// The line of text for a preview with so many pixels for each point of the finished image. `content` is the size of the image in those
    /// points, and `picture` what lies behind it.
    func line(around content: CGSize, density: Double, on picture: BackdropPicture?) -> Watermark? {
        guard let watermark, density > 0, content.width > 0, content.height > 0 else { return nil }
        let size = (width: max(Int((content.width * density).rounded()), 1), height: max(Int((content.height * density).rounded()), 1))
        var look = Look(self, around: size, scale: density)
        guard let picture else { return Watermark(watermark, on: look, around: size) }
        return picture.bitmap.read { image in
            look.backdrop = image
            return Watermark(watermark, on: look, around: size)
        }
    }
}
