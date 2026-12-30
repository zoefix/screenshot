import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// What everything on glass has in common: that it can be read, reached and heard.
@Suite struct GlassTests {
    private func glass(_ options: AccessOptions, isDark: Bool = true) throws -> CALayer {
        let glass = AccessOptions.$pretended.withValue(options) {
            GlassView(NSView(), insets: NSEdgeInsets(), cornerRadius: 10, isDark: isDark)
        }
        return try #require(glass.contentView?.layer)
    }

    @Test func nothingShinesThroughForThoseWhoDoNotWantIt() throws {
        let usual = try glass(AccessOptions()), solid = try glass(AccessOptions(isSolid: true))
        #expect(usual.backgroundColor?.alpha == 0.5 && solid.backgroundColor?.alpha == 1)
        #expect(try glass(AccessOptions(), isDark: false).backgroundColor == nil)
        #expect(try glass(AccessOptions(isSolid: true), isDark: false).backgroundColor?.alpha == 1)
        #expect(try usual.borderWidth == 0 && glass(AccessOptions(isContrasting: true)).borderWidth == 1)
    }

    /// The system lets everybody choose yellow.
    @Test(arguments: [NSColor.systemYellow, .systemGreen, .systemOrange, .systemBlue, .systemRed, .systemGray])
    func whiteCanBeReadOnEveryAccentColor(color: NSColor) {
        let strong = AccessOptions.$pretended.withValue(AccessOptions(isContrasting: true)) { color.underWhite }
        #expect(color.underWhite.contrastToWhite >= 3 && strong.contrastToWhite >= 4.5)
    }

    @Test func whatIsDarkEnoughStaysAsItIs() {
        let blue = NSColor(srgbRed: 0, green: 0.3, blue: 0.8, alpha: 1)
        #expect(blue.underWhite.contrastToWhite == blue.contrastToWhite)
        #expect(abs(NSColor.white.contrastToWhite - 1) < 0.01 && abs(NSColor.black.contrastToWhite - 21) < 0.01)
    }

    // MARK: Buttons

    @Test func buttonsSayWhatTheyAreAndWhichKeyDoesTheSame() {
        let tool = BarButton(.symbol("pin"), label: "Pin", key: "⇧⌘P", kind: .choice) {}, plain = BarButton(.symbol("pin"), label: "Pin") {}
        #expect(tool.accessibilityLabel() == "Pin" && tool.accessibilityHelp() == "access.key" && plain.accessibilityHelp() != "access.key")
        #expect(tool.accessibilityRole() == .radioButton && tool.accessibilityValue() as? Int == 0)
        tool.isChosen = true
        #expect(tool.accessibilityValue() as? Int == 1)
        let toggle = BarButton(.symbol("timer"), label: "Fade", kind: .toggle) {}
        #expect(toggle.accessibilityRole() == .checkBox)
    }

    /// A blue swatch in front of a blue circle looks like one that is not chosen.
    @Test func aChosenColorHasARing() {
        func ring(_ face: BarButton.Face, _ options: AccessOptions = AccessOptions()) -> CGFloat? {
            AccessOptions.$pretended.withValue(options) {
                let button = BarButton(face, label: "Blue", kind: .choice) {}
                button.isChosen = true
                return button.layer?.sublayers?.map(\.borderWidth).max()
            }
        }
        #expect(ring(.color(.systemBlue)) == 1.5 && ring(.symbol("pin")) == 0)
        #expect(ring(.symbol("pin"), AccessOptions(isColorless: true)) == 1.5 && ring(.symbol("pin"), AccessOptions(isContrasting: true)) == 1.5)
    }

    @Test func theKeyboardGoesFromButtonToButton() throws {
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 200, height: 60), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        var pressed: [Int] = [], described: [Bool] = []
        let buttons = (0..<4).map { index in BarButton(.text("\(index)"), label: "\(index)") { pressed.append(index) } } as [GlassButton]
        for button in buttons { window.contentView?.addSubview(button) }
        buttons[1].isEnabled = false
        buttons[2].onFocusChange = { described.append($0) }
        buttons.moveKeyboard(1)
        #expect(buttons[0].hasKeyboard && buttons[0].isFocused)
        buttons.moveKeyboard(1)
        #expect(buttons[2].hasKeyboard && !buttons[0].isFocused && described == [true], "one that cannot be pressed is left out")
        buttons[2].keyDown(with: try keyPress(KeyCode.space, " "))
        #expect(pressed == [2])
        for _ in 0..<2 { buttons.moveKeyboard(1) }
        #expect(buttons[0].hasKeyboard && described == [true, false], "around at the end")
        buttons.moveKeyboard(-1)
        #expect(buttons[3].hasKeyboard)
    }

    @Test func oneOfSeveralWordsIsChosen() throws {
        let segments = WordSegments(["One", "Two"], keys: ["1", "2"])
        let buttons = segments.arrangedSubviews.compactMap { $0 as? WordButton }
        #expect(segments.accessibilityRole() == .radioGroup && buttons.map { $0.accessibilityLabel() } == ["One", "Two"])
        segments.choose(1, isAnimated: false)
        #expect(buttons.map { $0.accessibilityValue() as? Int } == [0, 1] && buttons.allSatisfy { $0.accessibilityHelp() == "access.key" })
    }

    /// The buttons say the same, so the line below them would only be heard twice.
    @Test func hintsAreOnlyForTheEyes() {
        func all(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + all($0) } }
        let labels = all(KeyHints([("S", "Save"), ("", "Drag")])).compactMap { $0 as? NSTextField }, words = Set(labels.map(\.stringValue))
        #expect(words.isSuperset(of: ["S", "Save", "Drag"]) && labels.allSatisfy { !$0.isAccessibilityElement() })
    }

    @Test func aToastIsSaidOnce() {
        let ear = Ear()
        ear.listen { Toast.show("Copied", symbol: "checkmark", seconds: 0.1) }
        #expect(ear.words == ["Copied"])
    }
}

/// A key that is pressed.
func keyPress(_ code: Int, _ characters: String = "", _ flags: NSEvent.ModifierFlags = []) throws -> NSEvent {
    try #require(NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: characters,
        charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(code)))
}
