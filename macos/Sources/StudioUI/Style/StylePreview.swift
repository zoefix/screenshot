import ScreenshotKit
import SwiftUI

/// What the current look makes of a small sample, drawn with the numbers the real image gets.
struct StylePreview: View {
    private static let height: CGFloat = 206
    /// Room above and below the sample, in its own points, as long as there is no backdrop.
    private static let margin = 56.0
    /// Room around a backdrop, which ends where the finished image does.
    private static let inset: CGFloat = 12
    /// Pixels per point of the display that the sample could be from.
    private static let density = 2.0

    let look: OutputLook
    @State private var picture: BackdropPicture?
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let sample = SampleDocument.size, outline = RoundedRectangle(cornerRadius: 12, style: .continuous), hasBackdrop = look.backdrop != nil
        let padding = hasBackdrop ? look.padding(around: sample, scale: Self.density) : OutputLook.Padding(all: Self.margin)
        let whole = CGSize(width: sample.width + padding.left + padding.right, height: sample.height + padding.top + padding.bottom)
        let factor = (Self.height - (hasBackdrop ? 2 * Self.inset : 0)) / whole.height
        let corners = RoundedRectangle(cornerRadius: CGFloat(look.cornerRadius(forContent: sample)) * factor, style: .continuous)
        let blur = CGFloat(look.shadow?.sigma ?? 0) * factor, drop = CGFloat(look.shadow?.offsetY ?? 0) * factor
        ZStack {
            table
            ZStack(alignment: .topLeading) {
                if let backdrop = look.backdrop { BackdropSurface(backdrop: backdrop, size: whole, picture: picture) }
                SampleDocument()
                    .clipShape(corners)
                    .background {
                        corners.fill(.white).shadow(color: .black.opacity(look.shadow?.opacity ?? 0), radius: blur, y: drop)
                    }
                    .frame(width: sample.width * factor, height: sample.height * factor)
                    .offset(x: padding.left * factor, y: padding.top * factor)
                WatermarkLine(look: look, content: sample, factor: factor, picture: picture)
            }
            .frame(width: whole.width * factor, height: whole.height * factor, alignment: .topLeading)
            // Nothing reaches beyond a backdrop, and everything beyond none.
            .clipShape(Rectangle().inset(by: hasBackdrop ? 0 : -Self.height))
            .shadow(color: .black.opacity(hasBackdrop ? 0.2 : 0), radius: 4, y: 1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: Self.height)
        .clipShape(outline)
        .overlay { outline.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.5 : 0.06)) }
        // Not the corner radius and the padding: those follow a slider and must not lag behind it.
        .glides(with: look.shadow)
        .glides(with: look.backdrop)
        .glides(with: look.ratio)
        .glides(with: look.watermark == nil)
        .glides(with: look == OutputLook())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("studio.style.preview"))
        .accessibilityAddTraits(.isImage)
        .task(id: look.backdrop) { picture = await BackdropPicture.load(look.backdrop) }
    }

    /// What the image lies on: a pattern where it is transparent, and otherwise something calm that is no part of it.
    @ViewBuilder private var table: some View {
        if look.backdrop == nil, look != OutputLook() { Checkerboard() } else { Rectangle().fill(.quaternary) }
    }
}
