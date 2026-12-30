import AppKit
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// The controls of a long capture, without a window on the screen.
@Suite struct ScrollPanelTests {
    private final class Clock { var time = ContinuousClock.now }

    private let clock = Clock()

    private func panel(canPlay: Bool = true) -> ScrollPanel {
        let panel = ScrollPanel(beside: CGRect(x: 100, y: 100, width: 400, height: 300), now: { [clock] in clock.time })
        panel.canPlay = canPlay
        panel.show(.ready, isHorizontal: false)
        return panel
    }

    private func buttons<Kind: NSButton>(_ kind: Kind.Type, in panel: ScrollPanel) -> [Kind] {
        func all(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + all($0) } }
        return (panel.contentView.map(all) ?? []).compactMap { $0 as? Kind }
    }

    /// The only one with nothing but a symbol.
    private func playButton(in panel: ScrollPanel) throws -> BarButton { try #require(buttons(BarButton.self, in: panel).first) }

    /// Another picture has come.
    private func add(_ result: StitchProgress.Result, to panel: ScrollPanel) {
        panel.show(.scrolling(StitchProgress(result: result, length: 2000, position: 1200)), isHorizontal: false)
    }

    // MARK: The button

    @Test func onlyWhoeverMayTurnThePageHasAButtonForIt() throws {
        let panel = panel(canPlay: false), button = try playButton(in: panel)
        #expect(button.isHidden && panel.text == L("scroll.begin"))
        panel.canPlay = true
        #expect(!button.isHidden && panel.text == L("scroll.auto.begin"))
    }

    @Test func theSpaceBarDoesTheSame() throws {
        let panel = panel(), button = try playButton(in: panel)
        var actions: [ScrollPanel.Action] = []
        panel.onAction = { actions.append($0) }
        button.performClick(nil)
        panel.keyDown(with: try keyPress(KeyCode.space, " "))
        #expect(actions == [.play, .play])
        // The image is being finished, so nothing may change any more.
        panel.show(.finishing, isHorizontal: false)
        panel.keyDown(with: try keyPress(KeyCode.space, " "))
        #expect(actions.count == 2 && !button.isEnabled)
    }

    @Test func itsNameSaysWhatItDoesNext() throws {
        let panel = panel(), button = try playButton(in: panel)
        #expect(button.accessibilityLabel() == L("scroll.auto.start"))
        panel.show(isPlaying: true)
        #expect(button.accessibilityLabel() == L("scroll.auto.pause"))
        panel.show(isPlaying: false, because: .paused)
        #expect(button.accessibilityLabel() == L("scroll.auto.start"))
        #expect(buttons(NSButton.self, in: panel).filter { $0 is GlassButton }.allSatisfy { $0.accessibilityLabel()?.isEmpty == false })
    }

    @Test func theKeyboardGoesAroundAllOfThem() throws {
        let panel = panel(), play = try playButton(in: panel), tab = try keyPress(KeyCode.tab, "\t")
        let all = buttons(GlassButton.self, in: panel)
        #expect(all.count == 4 && all.first === play)
        all[0].takeKeyboard()
        for button in all[1...] + all[...0] {
            panel.keyDown(with: tab)
            #expect(button.hasKeyboard)
        }
    }

    /// Those of the system look as if they could not be pressed as long as the panel does not have the keyboard.
    @Test func doneAndCancelAreReadyWhereverTheKeyboardIs() throws {
        let panel = panel(), all = buttons(GlassButton.self, in: panel)
        var actions: [ScrollPanel.Action] = []
        panel.onAction = { actions.append($0) }
        #expect(all.suffix(2).map(\.keyEquivalent) == ["\r", "\u{1b}"] && all.allSatisfy { $0.alphaValue == 1 })
        for button in all.suffix(2) { button.performClick(nil) }
        #expect(actions == [.finish, .cancel])
    }

    // MARK: What it says

    @Test func everyEndingSaysWhatToDo() {
        let panel = panel()
        for ending in ScrollEnding.allCases {
            panel.show(isPlaying: true)
            #expect(panel.text == L("scroll.auto.going"))
            panel.show(isPlaying: false, because: ending)
            #expect(panel.text == ending.text && !ending.text.isEmpty)
        }
    }

    @Test func theReasonStaysUntilTheUserGoesOn() {
        let panel = panel()
        panel.show(isPlaying: true)
        panel.show(isPlaying: false, because: .end)
        // The last picture was still on its way.
        add(.appended, to: panel)
        #expect(panel.text == ScrollEnding.end.text)
        clock.time += .seconds(2)
        // Something on the page moves all the time.
        add(.unchanged, to: panel)
        #expect(panel.text == ScrollEnding.end.text)
        add(.lost, to: panel)
        #expect(panel.text == L("scroll.lost"))
        add(.appended, to: panel)
        #expect(panel.text == L("scroll.going"))
    }

    @Test func itDoesNotForgetHowToGoOnAfterALoss() {
        let panel = panel()
        panel.show(isPlaying: false, because: .lost)
        clock.time += .seconds(2)
        add(.lost, to: panel)
        #expect(panel.text == ScrollEnding.lost.text)
        add(.appended, to: panel)
        #expect(panel.text == L("scroll.going"))
    }

    /// Pictures come twenty times a second, and nobody wants to hear about each of them.
    @Test func voiceOverHearsWhatIsNew() {
        let ear = Ear(), panel = panel()
        ear.listen {
            for _ in 0..<3 { add(.appended, to: panel) }
            panel.show(isPlaying: true)
            for _ in 0..<3 { add(.appended, to: panel) }
            panel.show(isPlaying: false, because: .end)
            for _ in 0..<3 { add(.unchanged, to: panel) }
        }
        #expect(ear.empty() == [L("scroll.auto.going"), ScrollEnding.end.text])
        clock.time += .seconds(2)
        ear.listen { for result in [StitchProgress.Result.lost, .lost, .appended, .lost] { add(result, to: panel) } }
        #expect(ear.empty() == [L("scroll.lost"), L("scroll.lost")], "it was fine in between")
    }
}
