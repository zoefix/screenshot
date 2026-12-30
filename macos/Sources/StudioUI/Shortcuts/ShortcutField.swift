import ScreenshotKit
import SwiftUI

/// Shows a shortcut. Press it, then the new keys.
struct ShortcutField: View {
    let slot: ShortcutSlot
    @Environment(Studio.self) private var studio

    var body: some View {
        let recorder = studio.recorder, isRecording = recorder.slot == slot
        let hotKey = studio.preferences[slot.key], canClear = hotKey != nil && !isRecording
        HStack(spacing: 6) {
            Button { recorder.start(slot) } label: {
                Text(isRecording ? prompt : hotKey?.displayText ?? L("studio.shortcuts.none"))
                    .foregroundStyle(isRecording || hotKey != nil ? .primary : .secondary)
                    .frame(minWidth: 96)
            }
            .tint(isRecording ? Color.accentColor : nil)
            // While recording, a click means the user changed their mind.
            .allowsHitTesting(!isRecording)
            .accessibilityLabel(slot.title)
            .accessibilityValue(
                isRecording ? L("studio.shortcuts.press") : hotKey?.spokenText ?? L("studio.shortcuts.none"))
            .accessibilityHint(L("studio.shortcuts.hint"))

            Button { studio.preferences[slot.key] = nil } label: {
                Image(systemName: "xmark.circle.fill")
            }
            .buttonStyle(.borderless)
            .help(L("studio.shortcuts.clear"))
            .accessibilityLabel(L("studio.shortcuts.clear"))
            .opacity(canClear ? 1 : 0)
            .disabled(!canClear)
            .accessibilityHidden(!canClear)
        }
        .glides(with: isRecording)
        .onDisappear { if recorder.slot == slot { recorder.stop() } }
        .onChange(of: isRecording && recorder.isRefused) { _, isRefused in
            if isRefused { Announcement.say(L("studio.shortcuts.refused")) }
        }
        .onChange(of: isRecording) { _, isRecording in
            if isRecording { Announcement.say(L("studio.shortcuts.press")) } else if recorder.slot == nil { Announcement.say(outcome) }
        }
    }

    /// The keys that are set by now, and what is wrong with them.
    private var outcome: String {
        let keys = studio.preferences[slot.key]?.spokenText ?? L("studio.shortcuts.none")
        return [keys, studio.preferences.shortcutConflicts.text(for: .slot(slot))].compactMap(\.self).joined(separator: ". ")
    }

    /// The modifiers held down, as a sign that the keyboard is being listened to.
    private var prompt: String {
        let held = studio.recorder.held.symbols
        return held.isEmpty ? L("studio.shortcuts.press") : held + "…"
    }
}
