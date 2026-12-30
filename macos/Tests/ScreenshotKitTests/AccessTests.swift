import AppKit
import ScreenshotKit
import Testing

/// Hears what VoiceOver would say.
@MainActor
private final class Ear {
    private(set) var words: [String] = []

    func hear(_ word: String) { words.append(word) }
}

@MainActor @Suite struct AnnouncementTests {
    @Test func whatIsSaidGoesToWhoeverListens() {
        let ear = Ear()
        Announcement.$listener.withValue({ ear.hear($0) }) {
            Announcement.say("Copied")
            Announcement.say("")
            Announcement.say("There", waits: true)
        }
        #expect(ear.words == ["Copied", "There"])
    }

    @Test func onlyWhatHasComeOfItIsSaid() async {
        let ear = Ear(), late = LateAnnouncement(after: .milliseconds(40))
        await Announcement.$listener.withValue({ ear.hear($0) }) {
            for word in ["One", "Two", "Three"] { late.say { word } }
            for _ in 0..<500 where ear.words.isEmpty { try? await Task.sleep(for: .milliseconds(10)) }
            late.say { "Four" }
            late.cancel()
            late.say { nil }
            try? await Task.sleep(for: .milliseconds(200))
        }
        #expect(ear.words == ["Three"])
    }

    @Test func whoNeedsTimeGetsIt() {
        #expect(AccessOptions().patience(6) == 6)
        #expect(AccessOptions(needsTime: true).patience(6) == 60 && AccessOptions(needsTime: true).patience(90) == 90)
        let calm = AccessOptions.$pretended.withValue(AccessOptions(isCalm: true)) { AccessOptions.current }
        #expect(calm.isCalm && !calm.isContrasting)
    }
}

/// Tests run without the texts of the app, so whatever has a name in the language of the user is a key here.
@Suite struct SpokenKeysTests {
    @Test(arguments: [
        ("⇧⌘C", "Shift Command C"), ("⌃⌥⇧⌘", "Control Option Shift Command"), ("↩", "Return"), ("esc", "Escape"), ("Esc", "Escape"),
        ("⌫", "Delete"), ("⇥", "Tab"), ("Tab", "Tab"), ("F5", "F5"), ("⌥F12", "Option F12"), ("1 – 0", "1 – 0"), ("?", "?"), ("", ""),
        ("␣", "access.key.space"), ("Space", "access.key.space"), ("⌘→", "Command access.key.right"),
        ("← ↑ ↓ →", "access.key.arrows"), ("⌘ ← ↑ ↓ →", "Command access.key.arrows"),
    ])
    func keysAreCalledWhatIsPrintedOnThem(keys: String, names: String) {
        #expect(SpokenKeys.text(for: keys) == names)
    }
}

@MainActor @Suite struct ElementTests {
    @Test func onlyWhatCanBePressedSaysSo() {
        let ear = Ear(), area = CGRect(x: 10, y: 20, width: 30, height: 40)
        let button = DrawnElement(.button, place: { area }, onPress: { ear.hear("pressed") }), picture = DrawnElement(.image, place: { .zero })
        let press = #selector(DrawnElement.accessibilityPerformPress)
        #expect(button.isAccessibilitySelectorAllowed(press) && !picture.isAccessibilitySelectorAllowed(press))
        #expect(button.accessibilityPerformPress() && !picture.accessibilityPerformPress() && ear.words == ["pressed"])
        #expect(button.accessibilityFrame() == area && button.accessibilityRole() == .button)
    }

    @Test func whatIsInAMenuBecomesActions() {
        let ear = Ear(), menu = NSMenu()
        func group(_ title: String, _ count: Int) -> NSMenuItem {
            let item = NSMenuItem(title: title, action: nil, keyEquivalent: ""), inner = NSMenu()
            for index in 0..<count { inner.addItem(NSMenuItem("\(index)") { ear.hear("\(title) \(index)") }) }
            item.submenu = inner
            return item
        }
        menu.addItem(NSMenuItem("Copy") { ear.hear("copy") })
        menu.addItem(.separator())
        menu.addItem(NSMenuItem("Never", isEnabled: false) { ear.hear("never") })
        menu.addItem(group("Size", 2))
        // Nobody wants to go through all of these one after the other.
        menu.addItem(group("Language", 40))
        let actions = menu.spokenActions
        #expect(actions.map(\.name) == ["Copy", "Size: 0", "Size: 1"])
        for action in actions { _ = action.handler?() }
        #expect(ear.words == ["copy", "Size 0", "Size 1"])
    }
}
