import SwiftUI

/// A slider with its value next to it.
struct ValueSlider: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    /// The value as the user reads it.
    let text: String

    var body: some View {
        LabeledContent(title) {
            HStack {
                Slider(value: $value, in: range) { Text(title) }
                    .labelsHidden()
                    .frame(width: 190)
                    .accessibilityValue(text)
                Text(text)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .frame(width: 48, alignment: .trailing)
                    .accessibilityHidden(true)
            }
        }
    }
}
