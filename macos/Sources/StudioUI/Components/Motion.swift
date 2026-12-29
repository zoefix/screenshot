import SwiftUI

extension View {
    /// Glides to the new layout when the value changes, and jumps there when the user wants less motion.
    func glides(with value: some Equatable) -> some View {
        modifier(Gliding(value: value))
    }
}

private struct Gliding<Value: Equatable>: ViewModifier {
    let value: Value
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content.animation(reduceMotion ? nil : .smooth(duration: 0.3), value: value)
    }
}
