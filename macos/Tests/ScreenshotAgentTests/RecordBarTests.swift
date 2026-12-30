import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// The bar without a window on the screen.
@MainActor @Suite struct RecordBarTests {
    private let store = TemporaryPreferences()
    private var preferences: Preferences { store.preferences }

    private func bar() -> RecordBar {
        RecordBar(preferences: preferences, menus: RecordMenus(preferences: preferences, devices: CaptureDeviceList { nil }))
    }

    private func buttons<Kind: NSButton>(_ kind: Kind.Type, in bar: RecordBar) -> [Kind] {
        func all(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + all($0) } }
        return (bar.contentView.map(all) ?? []).compactMap { $0 as? Kind }
    }

    private func toggle(_ name: String, in bar: RecordBar) throws -> RecordToggle {
        try #require(buttons(RecordToggle.self, in: bar).first { $0.accessibilityLabel() == L(name) })
    }

    @Test func everyButtonSaysWhatItDoes() {
        let bar = bar()
        bar.offerOptions()
        #expect(buttons(RecordToggle.self, in: bar).count == 6)
        #expect(buttons(NSButton.self, in: bar).allSatisfy { $0.accessibilityLabel()?.isEmpty == false })
        bar.offerControls(sounds: [.system, .microphone])
        #expect(buttons(RecordToggle.self, in: bar).count == 5)
        #expect(buttons(NSButton.self, in: bar).allSatisfy { $0.accessibilityLabel()?.isEmpty == false })
    }

    @Test func togglesChangeThePreferences() throws {
        let bar = bar()
        bar.offerOptions()
        for (name, key) in [("record.camera", Key.recordCamera), ("record.clicks", Key.recordClicks), ("record.pointer", Key.recordPointer)] {
            let before = preferences[key], toggle = try toggle(name, in: bar)
            #expect(toggle.isOn == before)
            toggle.performClick(nil)
            #expect(preferences[key] != before && toggle.isOn != before)
        }
    }

    /// The menu says which keys, and the button only whether.
    @Test func keysComeBackTheWayTheyWere() throws {
        preferences[Key.recordKeys] = .all
        let bar = bar()
        bar.offerOptions()
        let toggle = try toggle("record.keys", in: bar)
        toggle.performClick(nil)
        #expect(preferences[Key.recordKeys] == .off && !toggle.isOn)
        toggle.performClick(nil)
        #expect(preferences[Key.recordKeys] == .all && toggle.isOn)
    }

    @Test func animationsHaveNoSound() throws {
        preferences[Key.recordFormat] = .gif
        let bar = bar()
        bar.offerOptions()
        #expect(try !toggle("record.systemSound", in: bar).isEnabled && !toggle("record.microphone", in: bar).isEnabled)
        #expect(try toggle("record.camera", in: bar).isEnabled)
        preferences[Key.recordFormat] = .mp4
        bar.refresh()
        #expect(try toggle("record.microphone", in: bar).isEnabled)
    }

    /// The preferences are for the next recording and stay as they are.
    @Test func soundsOfThisRecordingCanBeMuted() throws {
        preferences[Key.recordMicrophone] = true
        let bar = bar()
        var actions: [RecordBar.Action] = []
        bar.onAction = { actions.append($0) }
        bar.offerControls(sounds: [.system, .microphone])
        try toggle("record.microphone", in: bar).performClick(nil)
        try toggle("record.systemSound", in: bar).performClick(nil)
        try toggle("record.microphone", in: bar).performClick(nil)
        #expect(actions == [.mute([.microphone]), .mute([.microphone, .system]), .mute([.system])])
        #expect(preferences[Key.recordMicrophone] && preferences[Key.recordSystemSound])
    }

    @Test func aSilentRecordingHasNothingToMute() {
        let bar = bar()
        bar.offerControls(sounds: [])
        #expect(buttons(RecordToggle.self, in: bar).count == 3)
    }

    // MARK: Without a mouse

    @Test func theKeyboardGoesThroughAllOfIt() throws {
        let bar = bar()
        var actions: [RecordBar.Action] = []
        bar.onAction = { actions.append($0) }
        bar.offerOptions()
        let all = buttons(GlassButton.self, in: bar), tab = try keyPress(KeyCode.tab, "\t")
        var reached: Set<String> = []
        for _ in all {
            bar.keyDown(with: tab)
            reached.formUnion(all.filter { $0.hasKeyboard }.compactMap { $0.accessibilityLabel() })
        }
        #expect(reached.count == all.filter { $0.isEnabled }.count && reached.contains("record.format") && reached.contains("record.start"))
        bar.keyDown(with: try keyPress(KeyCode.returnKey, "\r"))
        bar.keyDown(with: try keyPress(KeyCode.escape))
        #expect(actions == [.start, .cancel])
    }

    @Test func whileItRunsReturnEndsIt() throws {
        let bar = bar()
        var actions: [RecordBar.Action] = []
        bar.onAction = { actions.append($0) }
        bar.offerControls(sounds: [])
        #expect(!bar.canBecomeKey, "the keyboard belongs to whatever is recorded")
        bar.keyDown(with: try keyPress(KeyCode.returnKey, "\r"))
        bar.keyDown(with: try keyPress(KeyCode.escape))
        #expect(actions == [.stop], "Escape only gives the keyboard back")
    }

    @Test func whatIsSwitchedOnIsAValue() throws {
        preferences[Key.recordCamera] = true
        let bar = bar()
        bar.offerOptions()
        let camera = try toggle("record.camera", in: bar)
        #expect(camera.accessibilityRole() == .checkBox && camera.accessibilityValue() as? Int == 1)
        camera.performClick(nil)
        #expect(camera.accessibilityValue() as? Int == 0)
        #expect(camera.accessibilityCustomActions()?.map(\.name) == ["record.options"])
        let format = try #require(buttons(BarMenuButton.self, in: bar).first)
        #expect(format.accessibilityLabel() == "record.format" && format.accessibilityValue() as? String == preferences[Key.recordFormat].name)
    }

    @Test func theMicrophoneSaysHowLoudItIs() {
        let wave = LevelWave()
        wave.level = 0.55
        #expect(wave.accessibilityRole() == .levelIndicator && wave.accessibilityValue() as? Double == 0.55)
        #expect(wave.accessibilityValueDescription()?.contains("55") == true)
    }
}
