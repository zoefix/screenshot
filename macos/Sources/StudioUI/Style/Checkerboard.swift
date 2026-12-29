import SwiftUI

/// Stands for transparency.
struct Checkerboard: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let isDark = scheme == .dark, side: CGFloat = 10
        Canvas { context, size in
            var squares = Path()
            for row in 0...Int(size.height / side) {
                for column in 0...Int(size.width / side) where (row + column).isMultiple(of: 2) {
                    let corner = CGPoint(x: CGFloat(column) * side, y: CGFloat(row) * side)
                    squares.addRect(CGRect(origin: corner, size: CGSize(width: side, height: side)))
                }
            }
            context.fill(squares, with: .color(Color(white: isDark ? 0.31 : 0.925)))
        }
        .background(Color(white: isDark ? 0.25 : 1))
        .accessibilityHidden(true)
    }
}
