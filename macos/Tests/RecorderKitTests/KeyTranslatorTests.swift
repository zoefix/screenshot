import Carbon.HIToolbox
import ScreenshotKit
import Testing
@testable import RecorderKit

/// The system tells the names of keys only on the main thread.
@MainActor @Suite struct KeyTranslatorTests {
    private let shortcuts = KeyTranslator(shown: .shortcuts), all = KeyTranslator(shown: .all)

    private func press(_ key: Int, _ modifiers: HotKey.Modifiers = [], _ characters: String = "") -> KeyPress {
        KeyPress(code: UInt16(key), modifiers: modifiers, characters: characters)
    }

    /// Whoever asks for shortcuts must never find a word they have typed in the movie.
    @Test func shortcutsLeaveOutWhatIsTyped() {
        for press in [press(kVK_ANSI_A, [], "a"), press(kVK_ANSI_A, [.shift], "A"), press(kVK_ANSI_L, [.option], "@"), press(kVK_Space, [], " "),
                      press(kVK_Return, [], "\r"), press(kVK_Delete, [.shift], "\u{7F}")] {
            #expect(shortcuts.stroke(for: press) == nil)
        }
    }

    @Test func shortcutsAreInTheOrderOfTheSystem() {
        #expect(shortcuts.stroke(for: press(kVK_RightArrow, [.command, .shift, .control, .option])) == .shortcut(["⌃", "⌥", "⇧", "⌘", "→"]))
        #expect(shortcuts.stroke(for: press(kVK_F5)) == .shortcut(["F5"]) && shortcuts.stroke(for: press(kVK_Escape)) == .key("esc"))
        guard case .shortcut(let caps) = shortcuts.stroke(for: press(kVK_ANSI_P, [.command, .shift], "P")) else {
            Issue.record("⇧⌘P is a shortcut")
            return
        }
        #expect(caps.count == 3 && Array(caps.dropLast()) == ["⇧", "⌘"])
    }

    @Test func allKeysRunTogetherAsText() {
        #expect(all.stroke(for: press(kVK_ANSI_A, [.shift], "A")) == .text("A") && all.stroke(for: press(kVK_ANSI_L, [.option], "@")) == .text("@"))
        #expect(all.stroke(for: press(kVK_Return, [], "\r")) == .key("↩") && all.stroke(for: press(kVK_LeftArrow, [], "\u{F702}")) == .key("←"))
        #expect(all.stroke(for: press(kVK_Tab, [.shift], "\u{19}")) == .shortcut(["⇧", "⇥"]))
        #expect(all.stroke(for: press(kVK_ANSI_E, [.option], "")) == nil, "a dead key types nothing yet")
    }

    @Test func modifiersShowThatSomethingIsComing() {
        #expect(shortcuts.held([.command, .shift]) == .held(["⇧", "⌘"]) && shortcuts.held([]) == .held([]))
        #expect(shortcuts.held([.shift]) == .held([]), "everybody who types a capital letter does that")
        #expect(KeyTranslator(shown: .off).held([.command]) == .held([]))
        #expect(KeyTranslator(shown: .off).stroke(for: press(kVK_F5)) == nil)
    }
}
