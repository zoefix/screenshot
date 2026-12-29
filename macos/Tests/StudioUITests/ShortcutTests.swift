import Carbon.HIToolbox
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct ShortcutConflictTests {
    private let temporary = TemporaryPreferences()
    private let shared = HotKey(keyCode: 0, modifiers: [.command, .option])

    @Test func theDefaultsAreFree() {
        for slot in ShortcutSlot.allCases {
            #expect(temporary.model.shortcutConflicts.others(than: .slot(slot)).isEmpty)
        }
    }

    @Test func bothRowsKnowOfEachOther() {
        temporary.model[Key.windowShortcut] = shared
        temporary.model[Key.delayedShortcut] = shared
        let conflicts = temporary.model.shortcutConflicts
        #expect(conflicts.others(than: .slot(.window)) == [.slot(.delayed)])
        #expect(conflicts.others(than: .slot(.delayed)) == [.slot(.window)])
        #expect(conflicts.others(than: .slot(.capture)).isEmpty)
    }

    @Test func threeOfTheSameAllShowUp() {
        for slot in [ShortcutSlot.window, .screen, .lastArea] { temporary.model[slot.key] = shared }
        #expect(temporary.model.shortcutConflicts.others(than: .slot(.screen)) == [.slot(.window), .slot(.lastArea)])
    }

    @Test func emptyShortcutsDoNotCollide() {
        for slot in ShortcutSlot.allCases { temporary.model[slot.key] = nil }
        for slot in ShortcutSlot.allCases {
            #expect(temporary.model.shortcutConflicts.others(than: .slot(slot)).isEmpty)
        }
    }

    @Test func theSystemsShortcutsCountOnlyWhileTheyAreReplaced() {
        temporary.model[Key.screenShortcut] = ShortcutConflicts.systemArea
        #expect(temporary.model.shortcutConflicts.others(than: .slot(.screen)).isEmpty)
        temporary.model[Key.replaceSystemShortcuts] = true
        #expect(temporary.model.shortcutConflicts.others(than: .slot(.screen)) == [.system])
        #expect(temporary.model.shortcutConflicts.others(than: .system) == [.slot(.screen)])
    }

    @Test func restoringTheDefaults() {
        #expect(temporary.model.hasDefaultShortcuts)
        temporary.model[Key.captureShortcut] = nil
        temporary.model[Key.windowShortcut] = shared
        #expect(!temporary.model.hasDefaultShortcuts)
        temporary.model.restoreDefaultShortcuts()
        #expect(temporary.model.hasDefaultShortcuts)
        #expect(temporary.model[Key.windowShortcut] == nil)
    }
}

@Suite struct ShortcutRecorderTests {
    private let temporary = TemporaryPreferences()
    private let outbox = Outbox()
    private let recorder: ShortcutRecorder

    init() {
        recorder = ShortcutRecorder(preferences: temporary.model, send: outbox.send) { _ in return {} }
    }

    private func press(_ code: Int, _ modifiers: HotKey.Modifiers = []) -> Bool {
        recorder.press(HotKey(keyCode: UInt16(code), modifiers: modifiers))
    }

    @Test func theGlobalShortcutsRestWhileRecording() {
        let modifiers: HotKey.Modifiers = [.command, .control]
        recorder.start(.window)
        #expect(outbox.empty() == [.suspendShortcuts])
        #expect(press(kVK_ANSI_W, modifiers))
        #expect(outbox.empty() == [.resumeShortcuts])
        #expect(recorder.slot == nil)
        #expect(temporary.model[Key.windowShortcut] == HotKey(keyCode: UInt16(kVK_ANSI_W), modifiers: modifiers))
    }

    @Test func escapeKeepsTheOldShortcut() {
        recorder.start(.capture)
        #expect(press(kVK_Escape))
        #expect(recorder.slot == nil)
        #expect(temporary.model[Key.captureShortcut] == Key.captureShortcut.defaultValue)
    }

    @Test(arguments: [kVK_Delete, kVK_ForwardDelete]) func deleteClears(code: Int) {
        recorder.start(.capture)
        #expect(press(code))
        #expect(recorder.slot == nil)
        #expect(temporary.model[Key.captureShortcut] == nil)
    }

    @Test func whatWouldSwallowTypingIsRefused() {
        recorder.start(.screen)
        #expect(press(kVK_ANSI_A))
        #expect(press(kVK_ANSI_A, [.shift]))
        #expect(recorder.isRefused)
        #expect(recorder.slot == .screen)
        #expect(temporary.model[Key.screenShortcut] == nil)
        #expect(press(kVK_F5))
        #expect(!recorder.isRefused)
        #expect(temporary.model[Key.screenShortcut] == HotKey(keyCode: UInt16(kVK_F5), modifiers: []))
    }

    @Test func escapeWithModifiersIsAShortcutLikeAnyOther() {
        let modifiers: HotKey.Modifiers = [.command, .option]
        recorder.start(.screen)
        #expect(press(kVK_Escape, modifiers))
        #expect(temporary.model[Key.screenShortcut] == HotKey(keyCode: UInt16(kVK_Escape), modifiers: modifiers))
    }

    @Test func tabMovesOn() {
        recorder.start(.screen)
        #expect(!press(kVK_Tab, [.shift]))
        #expect(recorder.slot == nil)
        #expect(outbox.commands == [.suspendShortcuts, .resumeShortcuts])
    }

    @Test func goingFromOneFieldToAnotherSuspendsOnce() {
        recorder.start(.capture)
        recorder.start(.window)
        recorder.start(.window)
        #expect(recorder.slot == .window)
        recorder.stop()
        recorder.stop()
        #expect(outbox.commands == [.suspendShortcuts, .resumeShortcuts])
    }

    @Test func nothingIsRecordedWithoutAField() {
        #expect(!press(kVK_ANSI_A, [.command]))
        #expect(outbox.commands.isEmpty)
    }

    @Test func listensOnlyWhileRecording() {
        var isListening = false
        let recorder = ShortcutRecorder(preferences: temporary.model, send: outbox.send) { _ in
            isListening = true
            return { isListening = false }
        }
        #expect(!isListening)
        recorder.start(.capture)
        #expect(isListening)
        recorder.stop()
        #expect(!isListening)
    }
}
