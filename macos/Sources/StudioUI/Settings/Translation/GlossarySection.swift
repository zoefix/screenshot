import ScreenshotKit
import SwiftUI

/// Words that are always translated in the same way, or never.
struct GlossarySection: View {
    @Environment(Studio.self) private var studio
    @State private var word = ""
    @State private var translation = ""
    @FocusState private var isAtWord: Bool

    var body: some View {
        let glossary = studio.preferences[Key.glossary]
        Section {
            ForEach(glossary.entries) { entry in
                GlossaryRow(entry: entry) { new in edit { $0.set(new) } } remove: { edit { $0.remove(entry.word) } }
            }
            HStack(spacing: 8) {
                TextField(L("translation.glossary.word"), text: $word, prompt: Text(L("translation.glossary.word"))).focused($isAtWord)
                GlossaryArrow()
                TextField(L("translation.glossary.translation"), text: $translation, prompt: Text(L("translation.glossary.kept")))
                Button(L("translation.glossary.add"), action: add).disabled(isEmpty || glossary.entries.count >= Glossary.limit)
            }
            .labelsHidden()
            .textFieldStyle(.roundedBorder)
            .onSubmit(add)
        } header: {
            Text(L("translation.glossary"))
        } footer: {
            Footnote(L("translation.glossary.note"))
        }
        .glides(with: glossary)
    }

    private var isEmpty: Bool { word.allSatisfy(\.isWhitespace) }

    private func add() {
        guard !isEmpty else { return }
        edit { $0.set(.init(word: word, translation: translation)) }
        (word, translation) = ("", "")
        isAtWord = true
    }

    private func edit(_ work: (inout Glossary) -> Void) {
        var glossary = studio.preferences[Key.glossary]
        work(&glossary)
        studio.preferences[Key.glossary] = glossary
    }
}

private struct GlossaryRow: View {
    let entry: Glossary.Entry
    let change: (Glossary.Entry) -> Void
    let remove: () -> Void
    @State private var translation = ""
    @FocusState private var isFocused: Bool

    var body: some View {
        HStack(spacing: 8) {
            Text(verbatim: entry.word).lineLimit(1).truncationMode(.middle).frame(maxWidth: .infinity, alignment: .leading)
            GlossaryArrow()
            TextField(L("translation.glossary.translation"), text: $translation, prompt: Text(L("translation.glossary.kept")))
                .labelsHidden()
                .accessibilityLabel(L("access.glossary.translation", entry.word))
                .textFieldStyle(.plain)
                .focused($isFocused)
                .onSubmit(finish)
            Button(action: remove) {
                Image(systemName: "minus.circle.fill")
                    .font(.system(size: 13.5))
                    .foregroundStyle(.secondary)
                    .frame(width: 24, height: 24)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .help(L("translation.glossary.remove", entry.word))
            .accessibilityLabel(L("translation.glossary.remove", entry.word))
        }
        .onChange(of: entry, initial: true) { translation = entry.translation ?? "" }
        .onChange(of: isFocused) { if !isFocused { finish() } }
    }

    private func finish() {
        guard translation != entry.translation ?? "" else { return }
        change(Glossary.Entry(word: entry.word, translation: translation))
    }
}

private struct GlossaryArrow: View {
    var body: some View { Image(systemName: "arrow.right").imageScale(.small).foregroundStyle(.tertiary).accessibilityHidden(true) }
}
