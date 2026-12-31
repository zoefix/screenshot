import ScreenshotKit
import SwiftUI

/// What the current look makes of a small sample, drawn with the numbers the real image gets.
struct StylePreview: View {
    private static let height: CGFloat = 206
    /// The most room above and below the sample without a backdrop, in its own points. Whatever is left of it, the sample keeps its size.
    private static let margins = 2 * OutputLook.shadowRoom.upperBound
    /// Between the finished image and the edge of the preview, at least.
    private static let inset: CGFloat = 12
    /// Pixels per point of the display that the sample could be from.
    private static let density = 2.0

    let look: OutputLook
    @State private var picture: BackdropPicture?
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let sample = SampleDocument.size, outline = RoundedRectangle(cornerRadius: 12, style: .continuous), isPlain = look == OutputLook()
        let padding = look.padding(around: sample, scale: Self.density)
        let whole = CGSize(width: sample.width + padding.left + padding.right, height: sample.height + padding.top + padding.bottom)
        let factor = (Self.height - 2 * Self.inset) / (look.backdrop == nil ? sample.height + Self.margins : whole.height)
        let corners = RoundedRectangle(cornerRadius: CGFloat(look.cornerRadius(forContent: sample)) * factor, style: .continuous)
        let blur = CGFloat(look.shadow?.sigma ?? 0) * factor, drop = CGFloat(look.shadow?.offsetY ?? 0) * factor
        ZStack {
            Rectangle().fill(.quaternary)
            ZStack(alignment: .topLeading) {
                if let backdrop = look.backdrop {
                    BackdropSurface(backdrop: backdrop, size: whole, picture: picture)
                } else if !isPlain {
                    Checkerboard()
                }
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
            // The finished image ends here, and so does everything in it.
            .clipShape(Rectangle())
            // Around a transparent image it would look like a part of that.
            .shadow(color: .black.opacity(look.backdrop == nil ? 0 : 0.2), radius: 4, y: 1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: Self.height)
        .clipShape(outline)
        .overlay { outline.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.5 : 0.06)) }
        // Not the corner radius, the padding and the shadow: those follow a slider and must not lag behind it.
        .glides(with: look.backdrop)
        .glides(with: look.ratio)
        .glides(with: look.watermark == nil)
        .glides(with: isPlain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("studio.style.preview"))
        .accessibilityAddTraits(.isImage)
        .task(id: look.backdrop) { picture = await BackdropPicture.load(look.backdrop) }
    }
}
