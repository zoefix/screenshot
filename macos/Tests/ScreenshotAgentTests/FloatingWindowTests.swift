import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@Suite struct ThumbnailAccessTests {
    private let store = TemporaryPreferences()

    private func thumbnail(capture: String? = "capture", saved: URL? = nil, movieSeconds: Double? = nil) -> Thumbnail {
        let context = FileSaver.Context(date: Date(), appName: nil, width: 80, height: 60, kind: .selection)
        return Thumbnail(
            image: solidPicture(80, 60, 0xFFFF_FFFF), size: CGSize(width: 40, height: 30), file: URL(filePath: "/nowhere/image.png"),
            savedFile: saved, context: context, settings: ExportSettings(store.preferences, style: .plain), origin: .zero, capture: capture,
            movieSeconds: movieSeconds)
    }

    private func view(_ thumbnail: Thumbnail) -> ThumbnailView {
        let view = ThumbnailView(thumbnail, seconds: 60)
        view.stopTimer()
        return view
    }

    @Test func everythingInTheMenuIsAnActionForVoiceOver() throws {
        let view = view(thumbnail())
        let names = try #require(view.accessibilityCustomActions()).map(\.name)
        #expect(names == [
            "action.copy", "action.save", "thumbnail.share", "thumbnail.edit", "selection.pin", "selection.read", "selection.translate",
            "thumbnail.open", "thumbnail.reveal", "action.close",
        ])
        #expect(view.accessibilityRole() == .button && view.accessibilityChildren()?.isEmpty == true)
        // What came from elsewhere has no capture behind it.
        let foreign = try #require(self.view(thumbnail(capture: nil)).accessibilityCustomActions()).map(\.name)
        #expect(foreign == ["action.copy", "action.save", "thumbnail.share", "thumbnail.open", "thumbnail.reveal", "action.close"])
    }

    @Test func aMovieSaysHowLongItIs() throws {
        let view = view(thumbnail(capture: nil, saved: URL(filePath: "/nowhere/movie.mp4"), movieSeconds: 75))
        #expect(view.accessibilityLabel() == "access.thumbnail.movie" && view.accessibilityValue() as? String == "01:15")
        let names = try #require(view.accessibilityCustomActions()).map(\.name)
        #expect(names.contains("thumbnail.trim") && !names.contains("action.save"))
    }

    @Test func everythingHasAKey() throws {
        let view = view(thumbnail())
        var done: [ThumbnailView.Action] = []
        view.onAction = { done.append($0) }
        let keys = [
            (KeyCode.returnKey, "\r"), (KeyCode.space, " "), (8, "c"), (1, "s"), (35, "p"), (31, "o"), (17, "t"), (KeyCode.escape, ""),
        ]
        for (code, letter) in keys { #expect(try view.handleKey(keyPress(code, letter)), "\(letter)") }
        #expect(done == [.edit, .open, .copy, .save, .pin, .read, .translate, .close])
        #expect(try view.handleKey(keyPress(8, "c", .command)) && done.last == .copy)
        #expect(try !view.handleKey(keyPress(7, "x")))
        #expect(view.accessibilityPerformPress() && done.last == .edit)
        let foreign = self.view(thumbnail(capture: nil))
        foreign.onAction = { done.append($0) }
        #expect(try !foreign.handleKey(keyPress(35, "p")) && foreign.handleKey(keyPress(KeyCode.returnKey, "\r")) && done.last == .open)
    }

    @Test func whoeverHasTheKeyboardIsNotLeftAlone() async throws {
        let view = ThumbnailView(thumbnail(), seconds: 0)
        var done: [ThumbnailView.Action] = []
        view.onAction = { done.append($0) }
        view.isAttended = true
        try await Task.sleep(for: .milliseconds(120))
        #expect(done.isEmpty)
        // As if nobody needed more time.
        AccessOptions.$pretended.withValue(AccessOptions()) { view.isAttended = false }
        #expect(await eventually { done == [.close] })
    }

    @Test func whatHasHappenedIsSaid() {
        #expect(thumbnail().words == "thumbnail.copied")
        #expect(thumbnail(saved: URL(filePath: "/nowhere/image.png")).words == "thumbnail.saved")
        #expect(thumbnail(saved: URL(filePath: "/nowhere/movie.mp4"), movieSeconds: 3).words == "record.saved")
        let view = view(thumbnail()), ear = Ear()
        ear.listen { view.confirm("Copied") }
        #expect(ear.words == ["Copied"])
    }
}

@Suite struct PinAccessTests {
    private func pin() -> PinPanel { PinPanel(TranslationSample.content()) }

    /// The system draws a line around everything that has a shadow, and that would be somewhere in the empty space.
    @Test func whatHasAShadowOfItsOwnGetsNoOther() {
        func panel(_ color: UInt32) -> PinPanel {
            PinPanel(ImageContent(
                picture: solidPicture(40, 30, color), region: PixelRect(x: 0, y: 0, width: 40, height: 30), scale: 2, origin: .zero, display: 1))
        }
        #expect(!panel(0x1000_0000).hasShadow && panel(0xFFFF_FFFF).hasShadow)
    }

    @Test func itIsAPictureWithActions() throws {
        let pin = pin(), picture = try #require(pin.contentView)
        #expect(picture.accessibilityRole() == .image && picture.accessibilityLabel() == "pin.name")
        #expect(picture.accessibilityValue() as? String == "access.pin.look")
        let names = try #require(picture.accessibilityCustomActions()).map(\.name)
        for name in ["action.copy", "action.save", "menu.text", "selection.translate", "editor.zoom.in", "access.pin.opacity: 60%", "pin.close"] {
            #expect(names.contains(name), "\(name)")
        }
        // While its text can be selected, VoiceOver has to get into it.
        pin.beginReading()
        #expect(picture.accessibilityRole() == .group)
        pin.endReading()
        #expect(picture.accessibilityRole() == .image)
    }

    @Test func itGrowsWithoutAWheel() throws {
        let pin = pin(), width = pin.frame.width
        #expect(try pin.performKeyEquivalent(with: keyPress(24, "+", .command)) && abs(pin.frame.width - width * 1.25) < 1)
        #expect(try pin.performKeyEquivalent(with: keyPress(27, "-", .command)) && abs(pin.frame.width - width) < 1)
        let menu = try #require(pin.contentView?.menu(for: keyPress(0)))
        let opacity = try #require(menu.items.first { $0.title == "access.pin.opacity" }?.submenu)
        #expect(opacity.items.filter { $0.state == .on }.map(\.title) == ["100%"])
        let half = try #require(opacity.items.first { $0.title == "40%" })
        NSApplication.shared.sendAction(try #require(half.action), to: half.target, from: half)
        #expect(abs(pin.alphaValue - 0.4) < 0.01)
    }

    @Test func lettingClicksThroughIsSaid() {
        let pin = pin(), ear = Ear()
        ear.listen {
            pin.isClickThrough = true
            pin.isClickThrough = false
        }
        #expect(ear.words == ["access.on", "access.off"])
    }
}

@Suite struct TextPanelAccessTests {
    private func panel() -> TextPanel { TextPanel(beside: CGRect(x: 0, y: 0, width: 100, height: 100), seconds: 60) }

    @Test func itSaysWhatWasRead() {
        let panel = panel(), ear = Ear()
        ear.listen {
            panel.show(.reading)
            panel.show(.found(ReadResult(text: "Hello", layout: "Hello")))
        }
        #expect(ear.empty() == ["read.copied: Hello"])
        ear.listen { panel.show(.found(ReadResult(codes: [FoundCode(text: "https://a.example", isQR: true, area: .zero)]))) }
        #expect(ear.empty() == ["read.copied: https://a.example"])
        ear.listen { panel.show(.nothing) }
        #expect(ear.empty() == ["read.nothing"])
    }

    @Test func severalCodesCanBeToldApart() {
        let panel = panel(), texts = ["https://a.example", "https://b.example"]
        panel.show(.found(ReadResult(codes: texts.map { FoundCode(text: $0, isQR: true, area: .zero) })))
        func all(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + all($0) } }
        let names = (panel.contentView.map(all) ?? []).compactMap { ($0 as? NSButton)?.accessibilityLabel() }
        for text in texts { #expect(names.contains("read.open \(text)") && names.contains("action.copy \(text)")) }
    }
}
