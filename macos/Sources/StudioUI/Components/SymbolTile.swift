import SwiftUI

/// A white symbol on a colored tile, like the icons in the sidebar of System Settings.
struct SymbolTile: View {
    let symbol: String
    let color: Color
    var size: CGFloat = 21

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.55, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(color.gradient, in: .rect(cornerRadius: size * 0.285, style: .continuous))
            .accessibilityHidden(true)
    }
}
