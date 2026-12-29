import ScreenshotKit
import SwiftUI

/// What the current look makes of a small sample, drawn with the numbers the real image gets.
struct StylePreview: View {
    private static let height: CGFloat = 206
    /// Room above and below the sample, in its own points, unless a backdrop brings its own.
    private static let margin: CGFloat = 56

    let look: OutputLook
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let sample = SampleDocument.size, outline = RoundedRectangle(cornerRadius: 12, style: .continuous)
        let margin = look.backdrop == nil ? Self.margin : CGFloat(look.padding.top)
        let scale = Self.height / (sample.height + 2 * margin)
        let radius = CGFloat(look.cornerRadius(forContent: sample)) * scale
        let blur = CGFloat(look.shadow?.sigma ?? 0) * scale, drop = CGFloat(look.shadow?.offsetY ?? 0) * scale
        let corners = RoundedRectangle(cornerRadius: radius, style: .continuous)
        ZStack {
            surface(margin: margin)
            SampleDocument()
                .clipShape(corners)
                .background {
                    corners.fill(.white).shadow(color: .black.opacity(look.shadow?.opacity ?? 0), radius: blur, y: drop)
                }
                .frame(width: sample.width * scale, height: sample.height * scale)
        }
        .frame(maxWidth: .infinity)
        .frame(height: Self.height)
        .clipShape(outline)
        .overlay { outline.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.5 : 0.06)) }
        // Not the corner radius and the padding: those follow a slider and must not lag behind it.
        .glides(with: look.shadow)
        .glides(with: look.backdrop)
        .glides(with: look == OutputLook())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("studio.style.preview"))
        .accessibilityAddTraits(.isImage)
    }

    @ViewBuilder private func surface(margin: CGFloat) -> some View {
        switch look.backdrop {
        case .gradient(let stops, let angle):
            let sample = CGRect(origin: .zero, size: SampleDocument.size)
            LinearGradient(stops, angle: angle, on: sample.insetBy(dx: -margin, dy: -margin).size)
        case .wallpaper:
            DesktopPicture()
        case nil where look == OutputLook():
            Rectangle().fill(.quaternary)
        case nil:
            Checkerboard()
        }
    }
}
