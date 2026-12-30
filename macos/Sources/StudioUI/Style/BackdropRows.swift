import ScreenshotKit
import SwiftUI

/// Everything there is to choose about a backdrop.
struct BackdropRows: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        BackdropRow()
        ValueSlider(
            title: L("studio.style.padding"), value: padding, range: 16...160,
            text: L("studio.value.points", Int(padding.wrappedValue)))
        RatioRow()
        WatermarkRow()
    }

    private var padding: Binding<Double> {
        let preferences = studio.preferences
        return Binding { preferences[Key.backdropPadding] } set: { preferences[Key.backdropPadding] = $0.rounded() }
    }
}

/// The shape of the finished image.
struct RatioRow: View {
    @Environment(Studio.self) private var studio
    @Environment(\.isNarrow) private var isNarrow

    var body: some View {
        Picker(selection: studio.preferences.binding(Key.outputRatio)) {
            ForEach(OutputRatio.allCases, id: \.self) { ratio in
                Text(ratio == .free ? L("studio.ratio.free") : ratio.rawValue).tag(ratio)
            }
        } label: {
            Text(L("studio.style.ratio"))
            if !isNarrow { Text(L("studio.style.ratio.note")) }
        }
    }
}

/// The line of text on the backdrop. It is there as soon as it is typed.
struct WatermarkRow: View {
    @Environment(Studio.self) private var studio
    @Environment(\.isNarrow) private var isNarrow
    @State private var draft = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if isNarrow {
                Text(L("studio.style.watermark"))
                field.settingsField(width: .infinity)
            } else {
                LabeledContent {
                    field.settingsField(width: 240)
                } label: {
                    Text(L("studio.style.watermark"))
                    Text(L("studio.style.watermark.note"))
                }
            }
            if hasNoRoom { Notice(L("studio.style.watermark.room")) }
        }
        .glides(with: hasNoRoom)
        .onChange(of: stored, initial: true) { if !isTyping { draft = stored } }
        .onChange(of: draft) {
            // The field itself is not cut off meanwhile: a word may take more letters until it is finished.
            let text = String(draft.prefix(Watermark.longest))
            if text != stored { studio.preferences[Key.watermark] = text }
        }
        .onChange(of: isTyping) { if !isTyping { draft = stored } }
    }

    private var field: some View {
        TextField(L("studio.style.watermark"), text: $draft, prompt: Text(L("studio.style.watermark.prompt"))).focused($isTyping)
    }

    private var stored: String { studio.preferences[Key.watermark] }

    /// As for the image in the preview. Its shape makes a difference as soon as there is a ratio.
    private var hasNoRoom: Bool {
        let look = studio.preferences.look(for: .backdrop)
        guard look.watermark != nil else { return false }
        return Watermark.size(in: look.padding(around: SampleDocument.size, scale: 2).bottom) == nil
    }
}
