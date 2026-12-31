import SwiftUI

/// A slider with its value next to it.
struct ValueSlider: View {
    let title: String
    /// What the value does, where there is room to say it.
    var note: String?
    @Binding var value: Double
    let range: ClosedRange<Double>
    /// The value as the user reads it.
    let text: String
    @Environment(\.isNarrow) private var isNarrow

    var body: some View {
        if isNarrow {
            VStack(spacing: 4) {
                LabeledContent(title) { number }
                slider
            }
        } else {
            LabeledContent {
                HStack {
                    slider.frame(width: 190)
                    number.frame(width: 48, alignment: .trailing)
                }
            } label: {
                Text(title)
                if let note { Text(note) }
            }
        }
    }

    private var slider: some View {
        Slider(value: $value, in: range) { Text(title) }.labelsHidden().accessibilityValue(text)
    }

    private var number: some View {
        Text(text).monospacedDigit().foregroundStyle(.secondary).accessibilityHidden(true)
    }
}
