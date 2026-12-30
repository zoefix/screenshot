import ScreenshotKit
import SwiftUI

/// The backdrops as small swatches, and a color well for the one that is a single color.
struct BackdropRow: View {
    @Environment(Studio.self) private var studio
    @Environment(\.isNarrow) private var isNarrow

    var body: some View {
        let chosen = studio.preferences[Key.backdrop]
        if isNarrow {
            VStack(alignment: .leading, spacing: 8) {
                LabeledContent(L("studio.style.background"), value: name(of: chosen))
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 36), spacing: 6, alignment: .leading)], alignment: .leading, spacing: 6) {
                    swatches(chosen)
                }
            }
            .glides(with: chosen)
        } else {
            LabeledContent {
                HStack(spacing: 4) { swatches(chosen) }
            } label: {
                Text(L("studio.style.background"))
                Text(name(of: chosen))
            }
            .glides(with: chosen)
        }
    }

    @ViewBuilder private func swatches(_ chosen: BackdropChoice) -> some View {
        let solid = studio.preferences[Key.backdropColor]
        ForEach(BackdropChoice.allCases, id: \.self) { choice in
            BackdropSwatch(
                backdrop: Backdrop(choice, solid: solid), name: name(of: choice), isChosen: choice == chosen
            ) { studio.preferences[Key.backdrop] = choice }
        }
        if chosen == .solid {
            ColorPicker(L("studio.backdrop.solid"), selection: color, supportsOpacity: false)
                .labelsHidden()
                .padding(.leading, 4)
        }
    }

    private func name(of choice: BackdropChoice) -> String { L("studio.backdrop.\(choice.rawValue)") }

    private var color: Binding<CGColor> {
        Binding {
            (RGB(hex: studio.preferences[Key.backdropColor]) ?? RGB(hex: 0xE8ECF4)).cgColor
        } set: {
            if let color = RGB($0) { studio.preferences[Key.backdropColor] = color.hex }
        }
    }
}

private struct BackdropSwatch: View {
    private static let size = CGSize(width: 28, height: 20)

    let backdrop: Backdrop
    let name: String
    let isChosen: Bool
    let choose: () -> Void
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6, style: .continuous)
        Button(action: choose) {
            fill
                .frame(width: Self.size.width, height: Self.size.height)
                .clipShape(shape)
                .overlay { shape.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.6 : 0.14)) }
                .padding(3)
                .overlay {
                    if isChosen {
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

    @ViewBuilder private var fill: some View {
        switch backdrop {
        case .gradient(let stops, let angle): LinearGradient(stops, angle: angle, on: Self.size)
        case .wallpaper: Rectangle().fill(.quaternary).overlay { Image(systemName: "photo").font(.system(size: 11)) }
        }
    }
}
