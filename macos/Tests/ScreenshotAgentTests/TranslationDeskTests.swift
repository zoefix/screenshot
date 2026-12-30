import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@Suite(.serialized) struct TranslationDeskTests {
    /// A display that nobody sees, and what happened on it.
    private final class Room {
        let display = TranslationScreen(
            frame: CGRect(x: 0, y: 0, width: 1440, height: 900), usable: CGRect(x: 0, y: 32, width: 1440, height: 868),
            free: CGRect(x: 0, y: 32, width: 1440, height: 798))
        var panels: [NSPanel] = []
        var focused: NSPanel?
        var delivered: [(order: ImageDelivery.Order, isNew: Bool)] = []
        var edited: [ImageContent] = []

        var environment: TranslationEnvironment {
            TranslationEnvironment(
                screen: { [display] _ in display }, pointer: { CGPoint(x: 700, y: 400) },
                present: { [weak self] panel, _ in self?.panels.append(panel) }, focus: { [weak self] in self?.focused = $0 },
                hasKeyboard: { [weak self] in self?.focused === $0 })
        }

        var outlets: TranslationController.Outlets {
            TranslationController.Outlets(
                deliver: { [weak self] order, isNew, _ in self?.delivered.append((order, isNew)) },
                edit: { [weak self] content, _ in self?.edited.append(content) })
        }
    }

    private let store = TemporaryPreferences()
    private let room = Room()

    private func desk(_ pasteboard: NSPasteboard = NSPasteboard(name: NSPasteboard.Name("screenshot-tests-translation"))) -> TranslationDesk {
        let client = FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        }
        let desk = TranslationDesk(
            preferences: store.preferences, planner: FakePlanner(), client: client, pasteboard: pasteboard, environment: room.environment)
        desk.outlets = room.outlets
        return desk
    }

    private func opened(_ desk: TranslationDesk, at spot: TranslationDesk.Spot = .home) async throws -> TranslationController {
        try desk.open(TranslationSample.content(), apps: ["com.example.notes"], details: TranslationDesk.Details(appName: "Notes"), at: spot)
        let controller = try #require(desk.current)
        #expect(await eventually { controller.translation.status == .done(nil) })
        return controller
    }

    // MARK: Where it is

    @Test func itLiesExactlyOnItsPixels() async throws {
        let controller = try await opened(desk()), panel = controller.panel
        #expect(Desktop.flipped(panel.frame) == CGRect(x: 300, y: 200, width: 100, height: 50))
        #expect(panel.level == .floating && panel.hasShadow && !controller.coversDisplay && room.focused === panel)
        #expect(room.panels.first === panel && room.panels.contains { $0 is TranslationBarPanel })
        controller.close(isAnimated: false)
    }

    @Test func onAPinItIsAsLargeAsThePin() async throws {
        let place = CGRect(x: 40, y: 60, width: 50, height: 25), controller = try await opened(desk(), at: .over(place))
        #expect(controller.place == place && Desktop.flipped(controller.panel.frame) == place.integral)
        controller.close(isAnimated: false)
        // The display that it was on is gone.
        let lost = try await opened(desk(), at: .over(CGRect(x: 5000, y: 60, width: 50, height: 25)))
        #expect(room.display.free.contains(lost.place))
        lost.close(isAnimated: false)
    }

    @Test func aLargeImageFromElsewhereFitsOntoTheScreen() throws {
        let region = PixelRect(x: 0, y: 0, width: 1800, height: 1200), desk = desk()
        let content = ImageContent(picture: solidPicture(1800, 1200, 0xFFFF_FFFF), region: region, scale: 1, origin: .zero, display: 1)
        try desk.open(content, at: .middle)
        let place = try #require(desk.current).place, free = room.display.free
        #expect(free.contains(place) && abs(place.midX - free.midX) < 1 && abs(place.width / place.height - 1.5) < 0.001)
        desk.current?.close(isAnimated: false)
        // A small one keeps its size.
        try desk.open(TranslationSample.content(), at: .middle)
        #expect(desk.current?.place.size == CGSize(width: 100, height: 50))
        desk.current?.close(isAnimated: false)
    }

    /// After scrolling the picture has another shape than the area that it was taken from.
    @Test func aLongCaptureStaysInSight() throws {
        let desk = desk(), area = CGRect(x: 300, y: 500, width: 200, height: 150), free = room.display.free
        func shown(_ width: Int, _ height: Int) throws -> CGRect {
            let region = PixelRect(x: 0, y: 0, width: width, height: height)
            let content = ImageContent(picture: solidPicture(width, height, 0xFFFF_FFFF), region: region, scale: 1, origin: .zero, display: 1)
            try desk.open(content, at: .over(area))
            defer { desk.current?.close(isAnimated: false) }
            return try #require(desk.current).place
        }
        // There is room for this one where it was taken.
        let short = try shown(200, 300)
        #expect(short == CGRect(x: 300, y: 500, width: 200, height: 300))
        for (width, height) in [(200, 500), (200, 4000), (3000, 150)] {
            let place = try shown(width, height)
            #expect(free.contains(place) && abs(place.midX - free.midX) < 1, "\(width) × \(height)")
        }
    }

    @Test func aWholeDisplayIsCovered() throws {
        let region = PixelRect(x: 0, y: 0, width: 1440, height: 900), desk = desk()
        try desk.open(ImageContent(picture: solidPicture(1440, 900, 0xFFFF_FFFF), region: region, scale: 1, origin: .zero, display: 1))
        let controller = try #require(desk.current)
        #expect(controller.coversDisplay && controller.panel.level == .statusBar && !controller.panel.hasShadow)
        let frame = controller.panel.frame
        controller.perform(.move(dx: 10, dy: 0))
        #expect(controller.panel.frame == frame)
        controller.close(isAnimated: false)
    }

    // MARK: One at a time

    @Test func aNewOneTakesThePlaceOfTheLast() async throws {
        let desk = desk(), first = try await opened(desk), second = try await opened(desk)
        #expect(first !== second && desk.current === second && first.translation.page == nil && second.translation.page != nil)
        second.close(isAnimated: false)
        #expect(desk.current == nil)
        second.close(isAnimated: false)
    }

    /// In the end nothing is left: neither the pictures nor whatever has shown them.
    @Test func nothingIsLeftOfAHundredTranslations() async throws {
        final class Trace {
            weak var controller: TranslationController?
            weak var picture: Bitmap?
            weak var atlas: Bitmap?
        }
        let desk = desk()
        var traces: [Trace] = []
        for round in 0..<100 {
            let trace = Trace()
            try desk.open(TranslationSample.content())
            trace.controller = desk.current
            trace.picture = desk.current?.translation.content.picture
            if round % 10 == 0 {
                #expect(await eventually { desk.current?.translation.words.count == 2 })
                trace.atlas = desk.current?.translation.words[0]?.atlas
                desk.current?.perform(.show(round % 20 == 0 ? .both : .original))
                desk.current?.openCard(of: 1)
            }
            desk.current?.close(isAnimated: false)
            traces.append(trace)
        }
        room.panels = []
        room.focused = nil
        #expect(await eventually { traces.allSatisfy { $0.controller == nil && $0.picture == nil && $0.atlas == nil } })
    }

    // MARK: Original, translation, both

    @Test func escapeTakesOneStepAfterTheOther() async throws {
        let desk = desk(), controller = try await opened(desk)
        controller.perform(.show(.both))
        let pair = try #require(controller.pair)
        #expect(pair.original.width == 100 && store.preferences[Key.translateView] == .both)
        controller.openCard(of: 1)
        #expect(controller.card?.id == 1 && room.focused === controller.card)
        controller.perform(.stepBack)
        #expect(controller.card == nil && controller.mode == .both && room.focused === controller.panel)
        controller.perform(.stepBack)
        // Leaving is no reason to forget what the user likes.
        #expect(controller.mode == .translation && controller.pair == nil && store.preferences[Key.translateView] == .both)
        #expect(await eventually { Desktop.flipped(controller.panel.frame) == CGRect(x: 300, y: 200, width: 100, height: 50) })
        controller.perform(.stepBack)
        #expect(desk.current == nil)
    }

    @Test func whoLikesBothGetsBoth() async throws {
        store.preferences[Key.translateView] = .both
        let controller = try await opened(desk())
        #expect(controller.mode == .both && controller.pair != nil)
        controller.perform(.show(.original))
        #expect(controller.surface.showsOriginal && store.preferences[Key.translateView] == .translation)
        controller.close(isAnimated: false)
    }

    @Test func optionShowsTheOriginalForAsLongAsItIsHeld() async throws {
        let controller = try await opened(desk())
        controller.panel.onOption?(true)
        #expect(controller.surface.showsOriginal && controller.mode == .translation)
        controller.panel.onOption?(false)
        #expect(!controller.surface.showsOriginal)
        // A window without the keyboard is not told when the key is let go, so somebody has to look.
        controller.surface.onOption?(true)
        #expect(controller.surface.showsOriginal)
        #expect(await eventually { !controller.surface.showsOriginal })
        controller.close(isAnimated: false)
    }

    // MARK: Taking it along

    @Test func theHistoryGetsEachPictureOnce() async throws {
        let controller = try await opened(desk())
        controller.perform(.copyPicture)
        controller.perform(.save)
        #expect(room.delivered.map(\.isNew) == [true, false])
        let copy = room.delivered[0].order, file = room.delivered[1].order
        #expect(copy.copies && !copy.saves && file.saves && copy.bundleID == "com.example.notes" && copy.appName == "Notes")
        #expect(copy.place == CGRect(x: 300, y: 200, width: 100, height: 50))
        controller.translation.restore(0, true)
        // Return copies and closes.
        controller.perform(.confirm)
        #expect(room.delivered.map(\.isNew) == [true, false, true] && controller.translation.page == nil)
    }

    @Test func theTextIsOnTheClipboard() async throws {
        let pasteboard = NSPasteboard.withUniqueName(), controller = try await opened(desk(pasteboard))
        defer { pasteboard.releaseGlobally() }
        controller.perform(.copyText)
        #expect(pasteboard.string(forType: .string) == "你好\n世界\n42")
        controller.close(isAnimated: false)
    }

    @Test func theEditorGetsTheTranslation() async throws {
        let desk = desk(), controller = try await opened(desk)
        controller.perform(.edit)
        #expect(await eventually { desk.current == nil })
        let picture = try #require(room.edited.first).picture
        #expect(picture.color(x: 15, y: 15)! == (0, 255, 0))
    }

    // MARK: Blocks

    @Test func theKeyboardReachesEveryBlock() async throws {
        let controller = try await opened(desk())
        controller.perform(.walk(1))
        #expect(controller.focused == 0)
        controller.perform(.walk(-1))
        #expect(controller.focused == 2)
        controller.perform(.walk(-1))
        controller.perform(.confirm)
        let card = try #require(controller.card)
        #expect(card.id == 1 && room.delivered.isEmpty)
        card.onWrite?("全世界")
        #expect(await eventually { controller.translation.words[1]?.block.text == "全世界" })
        controller.close(isAnimated: false)
    }

    /// The user has gone on typing in another app while the words were on their way.
    @Test func wordsThatComeLateDoNotTakeTheKeyboard() async throws {
        let controller = try await opened(desk())
        controller.openCard(of: 1)
        let card = try #require(controller.card)
        #expect(room.focused === card)
        room.focused = nil
        card.isWriting = true
        card.onWrite?("全世界")
        #expect(await eventually { controller.card == nil })
        #expect(room.focused == nil && controller.translation.words[1]?.block.text == "全世界")
        controller.close(isAnimated: false)
    }

    @Test func thePointerFindsWhatIsWritten() async throws {
        let controller = try await opened(desk()), surface = controller.surface
        // Two pixels for each point.
        #expect(surface.block(at: CGPoint(x: 10, y: 10)) == 0 && surface.block(at: CGPoint(x: 50, y: 25)) == 1)
        #expect(surface.block(at: CGPoint(x: 90, y: 10)) == nil && surface.block(at: CGPoint(x: 500, y: 10)) == nil)
        #expect(surface.area(of: 1)?.minX == 5)
        let blocks = try #require(surface.accessibilityChildren())
        #expect(blocks.count == 3 && (blocks[0] as? NSAccessibilityElement)?.accessibilityLabel() == "你好")
        controller.close(isAnimated: false)
    }

    @Test func everythingIsInTheMenu() async throws {
        let controller = try await opened(desk()), menu = controller.menu(for: 1)
        #expect(menu.items.filter { $0.state == .on }.map(\.title) == [TranslationMode.translation.name])
        #expect(menu.items.contains { $0.keyEquivalent == "p" } && menu.items.contains { $0.submenu != nil })
        #expect(menu.items.count > controller.menu(for: nil).items.count)
        controller.close(isAnimated: false)
    }

    // MARK: VoiceOver

    @Test func whatIsThereIsSaidOnce() async throws {
        let ear = Ear()
        try await ear.listen {
            let controller = try await opened(desk())
            #expect(ear.empty() == ["translate.here"], "not every step on the way")
            controller.perform(.walk(1))
            #expect(ear.empty() == ["你好"])
            controller.perform(.show(.both))
            #expect(ear.empty() == ["translate.both"])
            controller.perform(.copyText)
            #expect(ear.empty() == ["read.copied"])
            controller.close(isAnimated: false)
        }
    }

    @Test func theMenuIsThereWithoutOpeningIt() async throws {
        let controller = try await opened(desk())
        let names = try #require(controller.surface.accessibilityCustomActions()).map(\.name)
        for name in ["translate.copyPicture", "translate.copyText", "selection.pin", "action.close"] { #expect(names.contains(name), "\(name)") }
        #expect(!names.contains { $0.hasPrefix("translation.target") }, "that is a long list, and it has a button of its own")
        controller.close(isAnimated: false)
    }

    @Test func theBarSaysWhatItsPartsDo() async throws {
        let controller = try await opened(desk()), bar = try #require(controller.bar?.content)
        func all(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + all($0) } }
        let buttons = all(bar).compactMap { $0 as? GlassButton }
        #expect(buttons.count == 8 && buttons.allSatisfy { $0.accessibilityLabel()?.isEmpty == false && $0.accessibilityHelp() == "access.key" })
        #expect(buttons.filter { $0.accessibilityRole() == .radioButton }.map { $0.accessibilityValue() as? Int } == [0, 1, 0])
        // The symbol and the words say the same.
        let status = try #require(all(bar).first { $0 is StatusWords } as? StatusWords)
        let symbol = try #require(status.arrangedSubviews.first { $0 is NSImageView })
        #expect(!symbol.isHidden && !symbol.isAccessibilityElement())
        status.isShort = true
        #expect(symbol.isAccessibilityElement() && symbol.accessibilityLabel() == "translate.here")
        controller.close(isAnimated: false)
    }
}

@Suite struct TranslationCommandTests {
    @Test func keysMeanWhatTheyMeanEverywhere() throws {
        let keys: [(code: Int, letter: String, flags: NSEvent.ModifierFlags, wanted: TranslationCommand?)] = [
            (1, "s", [], .save), (35, "p", [], .pin), (14, "E", [], .edit), (37, "l", [], .languages), (18, "1", [], .show(.original)),
            (19, "2", [], .show(.translation)), (20, "3", [], .show(.both)), (8, "c", .command, .copyPicture),
            (8, "C", [.command, .shift], .copyText), (1, "s", .command, .save), (13, "w", .command, .close),
            (KeyCode.escape, "", [], .stepBack), (KeyCode.returnKey, "\r", [], .confirm), (KeyCode.enter, "\u{3}", [], .confirm),
            (KeyCode.tab, "\t", [], .walk(1)), (KeyCode.tab, "\u{19}", .shift, .walk(-1)), (KeyCode.right, "", [], .move(dx: 1, dy: 0)),
            (KeyCode.up, "", .shift, .move(dx: 0, dy: -10)), (7, "x", [], nil), (21, "4", [], nil), (12, "q", .command, nil), (1, "s", .control, nil),
        ]
        for key in keys {
            let event = try #require(NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: key.flags, timestamp: 0, windowNumber: 0, context: nil, characters: key.letter,
                charactersIgnoringModifiers: key.letter, isARepeat: false, keyCode: UInt16(key.code)))
            #expect(TranslationCommand(event) == key.wanted, "\(key)")
        }
    }
}

@Suite struct PairLayoutTests {
    private let free = CGRect(x: 0, y: 32, width: 1440, height: 798)

    @Test func theTranslationStaysWhereItIs() {
        let place = CGRect(x: 520, y: 120, width: 400, height: 560), layout = PairLayout(size: place.size, from: place, on: free)
        #expect(layout.translation == place && layout.original == place.offsetBy(dx: -432, dy: 0))
        #expect(layout.frame == CGRect(x: 88, y: 90, width: 832, height: 590))
    }

    @Test func whateverShowsThemLarger() {
        let wide = CGRect(x: 120, y: 300, width: 1200, height: 250), stacked = PairLayout(size: wide.size, from: wide, on: free)
        #expect(stacked.original.width == 1200 && stacked.original.maxY < stacked.translation.minY)
        #expect(stacked.original.minX == stacked.translation.minX)
        let square = CGRect(x: 120, y: 100, width: 700, height: 600), beside = PairLayout(size: square.size, from: square, on: free)
        #expect(beside.original.maxX < beside.translation.minX && beside.original.minY == beside.translation.minY)
        #expect(beside.original.width < 700)
    }

    @Test func nothingLeavesTheScreenOrGrows() {
        for width in [60.0, 500, 1440, 5000] {
            for height in [40.0, 300, 900, 4000] {
                for corner in [CGPoint.zero, CGPoint(x: 1300, y: 800), CGPoint(x: -400, y: 300)] {
                    let size = CGSize(width: width, height: height), place = CGRect(origin: corner, size: size)
                    let layout = PairLayout(size: size, from: place, on: free)
                    #expect(free.contains(layout.frame) && !layout.original.intersects(layout.translation), "\(size) at \(corner)")
                    #expect(layout.original.size == layout.translation.size && layout.original.width <= width, "\(size)")
                    #expect(abs(layout.original.width / layout.original.height - width / height) < 0.001 * width / height, "\(size)")
                }
            }
        }
    }

    @Test func bothMoveTogether() {
        let place = CGRect(x: 520, y: 120, width: 400, height: 560), layout = PairLayout(size: place.size, from: place, on: free)
        let moved = layout.moved(by: CGVector(dx: 10, dy: -5))
        #expect(moved.frame == layout.frame.offsetBy(dx: 10, dy: -5) && moved.translation == place.offsetBy(dx: 10, dy: -5))
    }
}
