import Testing
@testable import ScreenshotKit

@Suite struct HotKeyTests {
    @Test func survivesBeingStored() {
        let key = HotKey(keyCode: 18, modifiers: [.command, .shift])
        #expect(key.text == "shift+cmd+18")
        #expect(HotKey(text: key.text) == key)
    }

    @Test(arguments: ["", "cmd", "cmd+", "cmd+300", "hyper+18", "cmd+-1"]) func rejectsNonsense(text: String) {
        #expect(HotKey(text: text) == nil)
    }

    @Test func needsARealModifier() {
        #expect(!HotKey(keyCode: 0, modifiers: []).isUsable)
        #expect(!HotKey(keyCode: 0, modifiers: [.shift]).isUsable)
        #expect(HotKey(keyCode: 0, modifiers: [.option]).isUsable)
        #expect(HotKey(keyCode: 96, modifiers: []).isUsable)
    }

    @Test func showsModifiersInTheSystemOrder() {
        #expect(HotKey(keyCode: 36, modifiers: [.command, .shift, .option, .control]).displayText == "⌃⌥⇧⌘↩")
    }
}
