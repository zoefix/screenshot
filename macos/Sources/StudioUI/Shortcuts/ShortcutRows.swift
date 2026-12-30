import ScreenshotKit
import SwiftUI

/// One global shortcut with whatever is wrong with it.
struct ShortcutRow: View {
    let slot: ShortcutSlot
    @Environment(Studio.self) private var studio

    var body: some View {
        LabeledContent {
            ShortcutField(slot: slot)
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(slot.title)
                if let problem { Notice(problem) }
            }
        }
        .glides(with: problem)
    }

    private var problem: String? {
        if studio.recorder.slot == slot { return studio.recorder.isRefused ? L("studio.shortcuts.refused") : nil }
        return studio.preferences.shortcutConflicts.text(for: .slot(slot))
    }
}

/// Takes ⇧⌘3 and ⇧⌘4 over from the system. Its parts are rows of the section around it.
struct SystemShortcutsRows: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        ExplainedToggle(
            L("studio.shortcuts.replace"), note: L("studio.shortcuts.replace.note"),
            isOn: studio.preferences.binding(Key.replaceSystemShortcuts))
        if let problem = studio.preferences.shortcutConflicts.text(for: .system) { Notice(problem) }
    }
}

extension ShortcutConflicts {
    /// What is wrong with it, if anything is.
    func text(for owner: Owner) -> String? {
        others(than: owner).first.map { L("studio.shortcuts.duplicate", $0.title) }
    }
}

/// What the keys do while an area is being selected.
struct SelectionKeyList: View {
    private let columns = Array(repeating: GridItem(.flexible(), alignment: .leading), count: 2)

    var body: some View {
        LazyVGrid(columns: columns, spacing: 10) {
            ForEach(SelectionKey.all) { key in
                HStack(spacing: 8) {
                    HStack(spacing: 3) { ForEach(key.caps, id: \.self) { KeyCap(name: $0) } }
                    Text(L(key.meaning))
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(key.spokenText)
            }
        }
        .padding(.vertical, 4)
    }
}
