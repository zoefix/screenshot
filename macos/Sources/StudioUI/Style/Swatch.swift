import SwiftUI

nonisolated enum SwatchLayout {
    static let size = CGSize(width: 28, height: 20)
}

/// A small sample of a backdrop that can be chosen.
struct Swatch<Sample: View>: View {
    let name: String
    let isChosen: Bool
    /// Something is held over it that it would take.
    var isTargeted = false
    let choose: () -> Void
    @ViewBuilder let sample: Sample
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6, style: .continuous)
        Button(action: choose) {
            sample
                .frame(width: SwatchLayout.size.width, height: SwatchLayout.size.height)
                .clipShape(shape)
                .overlay { shape.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.6 : 0.14)) }
                .padding(3)
                .overlay {
                    if isChosen || isTargeted {
                        RoundedRectangle(cornerRadius: 9, style: .continuous)
                            .strokeBorder(Color.accentColor, lineWidth: 2)
                    }
                }
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
