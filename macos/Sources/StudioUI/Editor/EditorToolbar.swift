import ScreenshotKit
import SwiftUI

/// Turning and cropping, how close to look, and where the image goes.
struct EditorToolbar: ToolbarContent {
    let model: EditorModel
    let actions: EditorActions

    var body: some ToolbarContent {
        let isIdle = model.phase == .ready && model.crop == nil
        ToolbarItemGroup {
            button("editor.crop", "crop", key: "⌘K") { model.beginCropping() }.keyboardShortcut("k").disabled(!isIdle)
            button("editor.rotate", "rotate.right", key: "⌘R") { model.rotate() }.keyboardShortcut("r").disabled(!isIdle)
            button("editor.flip", "arrow.trianglehead.left.and.right.righttriangle.left.righttriangle.right") { model.flip() }.disabled(!isIdle)
        }
        ToolbarSpacer(.fixed)
        ToolbarItem { ZoomMenu(model: model) }
        ToolbarSpacer(.fixed)
        ToolbarItemGroup {
            Toggle(isOn: Binding { model.text.isReading || model.text.content != nil } set: { _ in model.toggleText() }) {
                Label(L("history.read"), systemImage: "text.viewfinder")
            }
            .help(L("history.read") + " (O)")
            .disabled(!isIdle)
            Button(action: actions.translate) { Label(L("selection.translate"), systemImage: "translate") }
                .help(L("selection.translate") + " (T)")
                .disabled(!isIdle)
            button("editor.share", "square.and.arrow.up", action: actions.share).disabled(!isIdle)
            button("action.save", "square.and.arrow.down", key: "⌘S", action: actions.save).keyboardShortcut("s").disabled(!isIdle)
        }
        ToolbarSpacer(.fixed)
        ToolbarItem {
            Button(action: actions.copy) { Label(L("action.copy"), systemImage: "doc.on.doc").labelStyle(.titleAndIcon) }
                .buttonStyle(.glassProminent)
                .help(L("action.copy") + " (⌘C)")
                .keyboardShortcut("c")
                .disabled(!isIdle)
        }
        ToolbarSpacer(.fixed)
        ToolbarItem {
            button("editor.inspector", "sidebar.trailing") { model.showsInspector.toggle() }
        }
    }

    private func button(_ name: String, _ symbol: String, key: String? = nil, action: @escaping () -> Void) -> some View {
        Button(action: action) { Label(L(name), systemImage: symbol) }.help(key.map { "\(L(name)) (\($0))" } ?? L(name))
    }
}

private struct ZoomMenu: View {
    let model: EditorModel

    var body: some View {
        Menu {
            Button(L("editor.zoom.fit")) { model.zoom = nil }.keyboardShortcut("9")
            Button("100%") { model.zoom = 1 }.keyboardShortcut("0")
            Button("200%") { model.zoom = 2 }
            Divider()
            Button(L("editor.zoom.in")) { model.zoom = min(model.shownZoom * 1.25, 8) }.keyboardShortcut("+")
            Button(L("editor.zoom.out")) { model.zoom = max(model.shownZoom / 1.25, 0.05) }.keyboardShortcut("-")
        } label: {
            Text(verbatim: "\(Int((model.shownZoom * 100).rounded()))%").monospacedDigit().frame(minWidth: 42)
        }
        .help(L("editor.zoom"))
        .accessibilityLabel(L("editor.zoom"))
        .disabled(model.phase != .ready)
    }
}
