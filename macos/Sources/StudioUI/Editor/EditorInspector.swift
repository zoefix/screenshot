import ScreenshotKit
import SwiftUI

/// How the finished image looks.
struct EditorInspector: View {
    private static let sizes: [CGFloat] = [1, 0.75, 0.5, 0.25]

    let model: EditorModel
    @Environment(Studio.self) private var studio

    var body: some View {
        @Bindable var model = model
        Form {
            Section(L("studio.style.style")) {
                Picker(L("studio.style.style"), selection: $model.style) {
                    ForEach(OutputStyle.allCases, id: \.self) { Text(L("studio.style.\($0.rawValue)")).tag($0) }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .frame(maxWidth: .infinity)
                PresetMenu(style: $model.style)
            }
            if model.entry.style != .plain {
                Section {
                    ShapeRows(style: model.entry.style)
                } header: {
                    Text(L("studio.style.shape"))
                } footer: {
                    if model.entry.style != .backdrop { Footnote(L("editor.look.note")) }
                }
            }
            if model.entry.style == .backdrop {
                Section {
                    BackdropRows()
                } header: {
                    Text(L("studio.style.backdrop"))
                } footer: {
                    Footnote(L("editor.look.note"))
                }
            }
            Section(L("studio.style.output")) {
                Picker(L("editor.size"), selection: $model.exportScale) {
                    ForEach(Self.sizes, id: \.self) { Text($0, format: .percent).tag($0) }
                }
                FormatRows()
            }
        }
        .formStyle(.grouped)
        .environment(\.isNarrow, true)
        .disabled(model.phase != .ready || model.crop != nil)
        .glides(with: model.entry.style)
    }
}

extension EnvironmentValues {
    /// Rows put their controls below their names instead of next to them.
    @Entry var isNarrow = false
}
