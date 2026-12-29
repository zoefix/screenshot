import AppKit
import ScreenshotKit
import SwiftUI

/// The template for file names, its parts as buttons and an example of the result.
struct FileNameRow: View {
    @Environment(Studio.self) private var studio
    @State private var draft = ""
    @State private var opened = Date()
    @FocusState private var isEditing: Bool

    var body: some View {
        LabeledContent(L("studio.capture.name")) {
            VStack(alignment: .leading, spacing: 8) {
                TextField(L("studio.capture.name"), text: $draft, prompt: Text(standard))
                    .labelsHidden()
                    .textFieldStyle(.roundedBorder)
                    .focused($isEditing)
                HStack(spacing: 6) {
                    ForEach(FileNameToken.allCases) { token in
                        Button(token.title) { insert(token.text) }
                            .help(token.text)
                            .accessibilityLabel(L("studio.capture.name.insert", token.title))
                    }
                }
                .controlSize(.small)
                Text(L("studio.capture.name.example", example))
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            .frame(width: 340)
        }
        .onChange(of: stored, initial: true) { if !isEditing { draft = shown } }
        .onChange(of: draft) {
            let text = FileNameTemplate.stored(for: draft, standard: standard)
            if text != stored { studio.preferences[Key.fileNameTemplate] = text }
        }
        // An empty field means the default, so that is what it shows once the user has left it.
        .onChange(of: isEditing) { if !isEditing { draft = shown } }
    }

    private var standard: String { L("file.defaultTemplate") }
    private var stored: String { studio.preferences[Key.fileNameTemplate] }
    private var shown: String { FileNameTemplate.shown(for: stored, standard: standard) }

    private var example: String {
        FileNameTemplate.example(shown, at: opened, format: studio.preferences[Key.imageFormat])
    }

    private func insert(_ token: String) {
        // The field editor knows where the cursor is, and what it inserts can be undone.
        if isEditing, let editor = NSApp.keyWindow?.firstResponder as? NSTextView, editor.isFieldEditor {
            editor.insertText(token, replacementRange: editor.selectedRange())
        } else {
            draft += token
        }
    }
}
