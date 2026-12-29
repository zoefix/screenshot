import ScreenshotKit
import SwiftUI

struct ShortcutsPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences
        Form {
            Section {
                ForEach(ShortcutSlot.allCases) { ShortcutRow(slot: $0) }
                HStack {
                    Spacer()
                    Button(L("studio.shortcuts.restore")) {
                        studio.recorder.stop()
                        preferences.restoreDefaultShortcuts()
                    }
                    .disabled(preferences.hasDefaultShortcuts)
                }
            } header: {
                Text(L("studio.shortcuts.title"))
            } footer: {
                Footnote(L("studio.shortcuts.help"))
            }

            Section {
                SystemShortcutsRows()
                if preferences[Key.replaceSystemShortcuts] {
                    LabeledContent {
                        Button(L("studio.shortcuts.keyboard")) { SystemSettings.openKeyboardShortcuts() }
                    } label: {
                        Footnote(L("studio.shortcuts.keyboard.note"))
                    }
                }
            }

            Section(L("studio.keys.title")) { SelectionKeyList() }
        }
        .formStyle(.grouped)
        .glides(with: preferences[Key.replaceSystemShortcuts])
        .glides(with: preferences.shortcutConflicts)
    }
}
