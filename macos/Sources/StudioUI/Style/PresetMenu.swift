import ScreenshotKit
import SwiftUI

/// The looks that the user has kept: to choose one, to keep the current one, and to get rid of them.
struct PresetMenu: View {
    /// Of whatever is being looked at. All else that makes up a look is in the settings.
    @Binding var style: OutputStyle
    /// Whether something in this style is possible here.
    var isPossible: (OutputStyle) -> Bool = { _ in true }
    @Environment(Studio.self) private var studio
    @Environment(\.isNarrow) private var isNarrow
    @State private var isNaming = false
    @State private var name = ""
    @State private var isAsking = false
    /// The one that goes as soon as the user agrees.
    @State private var doomed = ""

    var body: some View {
        let presets = studio.preferences[Key.stylePresets], look = studio.preferences.look(for: style)
        Group {
            if isNarrow {
                LabeledContent(L("studio.presets")) {
                    menu(presets.all.first { $0.look == look }?.name ?? L("studio.presets.none"), presets, look)
                }
            } else {
                menu(L("studio.presets"), presets, look).fixedSize()
            }
        }
        .alert(L("studio.presets.name"), isPresented: $isNaming) {
            TextField(L("studio.presets.name.prompt"), text: $name)
            Button(L("action.save"), action: keep).keyboardShortcut(.defaultAction)
            Button(L("action.cancel"), role: .cancel) {}
        } message: {
            Text(L("studio.presets.name.note"))
        }
        .background {
            Color.clear.alert(L("studio.presets.delete", doomed), isPresented: $isAsking) {
                Button(L("history.delete"), role: .destructive) { remove(doomed) }
                Button(L("action.cancel"), role: .cancel) {}
            } message: {
                Text(L("studio.presets.delete.note"))
            }
        }
    }

    private func menu(_ title: String, _ presets: StylePresets, _ look: OutputLook) -> some View {
        Menu(title) {
            ForEach(presets.all) { preset in
                Toggle(preset.name, isOn: Binding { preset.look == look } set: { _ in choose(preset) }).disabled(!isPossible(preset.style))
            }
            if !presets.all.isEmpty { Divider() }
            Button(L("studio.presets.save")) {
                name = presets.freeName()
                isNaming = true
            }
            .disabled(presets.isFull)
            if presets.isFull { Text(L("studio.presets.full", StylePresets.limit)) }
            if !presets.all.isEmpty {
                Menu(L("history.delete")) {
                    ForEach(presets.all) { preset in
                        Button(preset.name) {
                            doomed = preset.name
                            isAsking = true
                        }
                    }
                }
            }
        }
    }

    // MARK: Actions

    private func choose(_ preset: StylePreset) {
        studio.preferences.styleSettings = preset.settings
        style = preset.style
        clean()
    }

    private func keep() {
        let preferences = studio.preferences
        var presets = preferences[Key.stylePresets]
        let chosen = StylePresets.cleaned(name)
        presets.keep(StylePreset(name: chosen.isEmpty ? presets.freeName() : chosen, style: style, settings: preferences.styleSettings))
        preferences[Key.stylePresets] = presets
        clean()
    }

    private func remove(_ name: String) {
        var presets = studio.preferences[Key.stylePresets]
        presets.remove(name)
        studio.preferences[Key.stylePresets] = presets
        clean()
    }

    /// Now somebody's picture may not be needed any more.
    private func clean() {
        let needed = studio.preferences.store.neededBackdropPictures
        Task.detached(priority: .utility) { BackdropPictures().clean(keeping: needed) }
    }
}

nonisolated extension StylePresets {
    /// To begin with, because hardly anybody wants to think about it for long.
    func freeName(_ name: (Int) -> String = { L("studio.presets.name.usual", $0) }) -> String {
        // One more than there can be.
        let names = (1...Self.limit + 1).map(name)
        return names.first { self[$0] == nil } ?? names[0]
    }
}
