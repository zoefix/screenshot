import ScreenshotCore
import ScreenshotKit
import SwiftUI

/// What lies behind an image, as the finished image has it.
struct BackdropSurface: View {
    let backdrop: Backdrop
    /// Of the finished image. Where which color is depends on its shape.
    let size: CGSize
    let picture: BackdropPicture?

    var body: some View {
        switch backdrop {
        case .gradient(let stops, let angle): LinearGradient(stops, angle: angle, on: size)
        case .wallpaper, .picture:
            // The color the finished image gets when the picture cannot be read.
            Color(Backdrop.missing)
                .overlay {
                    if let picture { Image(decorative: picture.image, scale: 2).resizable().scaledToFill() }
                }
                .clipped()
                .glides(with: picture)
        }
    }
}

/// The line of text on a backdrop, as the finished image has it. Its place is counted from the top left corner of everything.
struct WatermarkLine: View {
    let look: OutputLook
    /// Of the image alone, in points of the finished image.
    let content: CGSize
    /// Points on the screen for each of those.
    let factor: CGFloat
    let picture: BackdropPicture?
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        let line = look.line(around: content, density: factor * displayScale, on: picture)
        if let line, let image = line.picture()?.image() {
            Image(decorative: image, scale: displayScale)
                .offset(x: CGFloat(line.area.x) / displayScale, y: CGFloat(line.area.y) / displayScale)
        }
    }
}
