import SwiftUI

/// A key as it looks on the keyboard.
struct KeyCap: View {
    let name: String
    var isLarge = false
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: isLarge ? 8 : 5, style: .continuous)
        Text(name)
            .font(.system(size: isLarge ? 17 : 11, weight: .medium, design: .rounded))
            .padding(.horizontal, isLarge ? 10 : 6)
            .frame(minWidth: isLarge ? 36 : 22, minHeight: isLarge ? 34 : 20)
            .background(.quaternary, in: shape)
            .overlay { shape.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.6 : 0.08)) }
    }
}
