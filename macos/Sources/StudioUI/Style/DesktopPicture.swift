import AppKit
import ImageIO
import ScreenshotKit
import SwiftUI

/// The picture on the user's desktop. Loaded only where it is shown, because reading it may need the user's consent.
struct DesktopPicture: View {
    private nonisolated static let longestSide = 1100

    @State private var image: CGImage?

    var body: some View {
        // The color the finished image gets when the picture cannot be read.
        Color(RGB(hex: 0x3A3D46))
            .overlay {
                if let image { Image(decorative: image, scale: 2).resizable().scaledToFill() }
            }
            .clipped()
            .glides(with: image != nil)
            .task {
                guard let screen = NSScreen.main,
                      let file = NSWorkspace.shared.desktopImageURL(for: screen) else { return }
                image = await Self.load(file)
            }
    }

    @concurrent
    private nonisolated static func load(_ file: URL) async -> CGImage? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: longestSide,
        ]
        guard let source = CGImageSourceCreateWithURL(file as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary)
        else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}
