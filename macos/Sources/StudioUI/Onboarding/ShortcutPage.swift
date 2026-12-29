import ScreenshotKit
import SwiftUI

struct ShortcutPage: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        OnboardingPage(
            title: L("studio.onboarding.shortcut.title"), text: L("studio.onboarding.shortcut.text"), isForm: true
        ) {
            SymbolTile(symbol: SettingsPane.shortcuts.symbol, color: SettingsPane.shortcuts.color, size: 64)
        } content: {
            Form {
                Section { ShortcutRow(slot: .capture) }
                Section { SystemShortcutsRows() }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            .scrollBounceBehavior(.basedOnSize)
            .glides(with: studio.preferences.shortcutConflicts)
        }
    }
}
