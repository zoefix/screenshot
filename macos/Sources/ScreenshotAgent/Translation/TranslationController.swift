import AppKit
import Export
import ScreenshotKit

/// One translation on the screen: the picture, the bar next to it, and the card of a block.
final class TranslationController {
    /// What the rest of the app does with it.
    struct Outlets {
        /// Copies or saves a picture, which is new when the history does not have it yet.
        var deliver: (ImageDelivery.Order, _ isNew: Bool, @escaping @Sendable () async throws -> ImageContent) -> Void = { _, _, _ in }
        var pin: (ImageContent, ImageDelivery.Order) throws -> Void = { _, _ in }
        var edit: (ImageContent, ImageDelivery.Order) -> Void = { _, _ in }
        var openSettings: () -> Void = {}
        var failed: (any Error) -> Void = { _ in }
        /// Nothing is left of this translation.
        var closed: () -> Void = {}
    }

    private static let motion = 0.24
    private static let fading = 0.14
    /// For the caption that may follow on the far side of the bar.
    private static let captionRoom: CGFloat = 34

    let translation: PictureTranslation
    let panel: TranslationPanel
    let surface: TranslationSurface
    private(set) var bar: TranslationBarPanel?
    private(set) var mode = TranslationMode.translation

    let apps: [String]
    let details: TranslationDesk.Details
    let preferences: Preferences
    let pasteboard: NSPasteboard
    let environment: TranslationEnvironment
    let outlets: Outlets

    /// Where the picture is when it is alone, in desktop points.
    private(set) var place: CGRect
    /// Where both pictures are while the original is next to the translation.
    private(set) var pair: PairLayout?
    /// The picture is that of a whole display, and lies on all of it.
    let coversDisplay: Bool

    // Used by the other files of this type: what they have opened, and what the pointer and the keyboard have reached.
    var card: BlockCard?
    var note: GlassNote?
    var resting: Task<Void, Never>?
    var pointed: Int?
    var focused: Int?
    /// The keyboard was used last, so what it has reached is marked.
    var isWalking = false
    /// What the history has already.
    var keptEdition = 0
    var isWaitingForSettings = false

    /// The upper left corner of the window, in desktop points.
    private var origin = CGPoint.zero
    /// The user likes to see both, but there is nothing to compare yet.
    private var wantsBoth: Bool
    private var isOptionHeld = false
    private var isClosed = false
    private var folding: Task<Void, Never>?
    private var settling: Task<Void, Never>?
    private var peeking: Task<Void, Never>?

    /// `picture` is what is shown at `place`. It may have fewer pixels than what is translated.
    init(
        _ translation: PictureTranslation, picture: Bitmap, at place: CGRect, apps: [String], details: TranslationDesk.Details,
        preferences: Preferences, pasteboard: NSPasteboard, environment: TranslationEnvironment, outlets: Outlets
    ) {
        self.translation = translation
        self.place = place
        self.apps = apps
        self.details = details
        self.preferences = preferences
        self.pasteboard = pasteboard
        self.environment = environment
        self.outlets = outlets
        let display = environment.screen(place.center).frame
        coversDisplay = !display.isEmpty && place.insetBy(dx: -0.5, dy: -0.5).contains(display)
        wantsBoth = preferences[Key.translateView] == .both
        surface = TranslationSurface(picture, pixels: translation.size, isShaped: translation.content.isShaped)
        panel = TranslationPanel(surface, frame: Desktop.flipped(place.integral), coversDisplay: coversDisplay)
        surface.canBeDragged = !coversDisplay
    }

    var isCalm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

    // MARK: Opening and closing

    func open() {
        connect()
        arrange(in: place, from: (place, place), seconds: 0)
        environment.present(panel, nil)
        panel.makeFirstResponder(surface)
        environment.focus(panel)
        surface.isReading = true
        translation.start()

        let content = TranslationBar { [weak self] in self?.languageMenu() ?? NSMenu() }
        content.onCommand = { [weak self] in
            self?.focus()
            self?.perform($0)
        }
        content.onAction = { [weak self] in
            self?.focus()
            self?.perform($0)
        }
        let bar = TranslationBarPanel(content, level: panel.level, present: environment.present)
        self.bar = bar
        refreshBar(isAnimated: false)
        environment.present(bar, panel)
        bar.appear(isCalm: isCalm)
    }

    /// Whoever uses the bar goes on with the keyboard over here, unless there is something to type.
    private func focus() { if card == nil { environment.focus(panel) } }

    private func connect() {
        panel.onCommand = { [weak self] in self?.perform($0) }
        panel.onOption = { [weak self] in self?.showOriginal(while: $0) }
        panel.onMove = { [weak self] in self?.moved() }
        panel.onReturn = { [weak self] in self?.returned() }
        surface.onHover = { [weak self] in self?.hovered($0) }
        surface.onClick = { [weak self] in self?.clicked($0) }
        surface.onMenu = { [weak self] in self?.menu(for: $0) ?? NSMenu() }
        surface.onOption = { [weak self] in self?.showOriginal(while: $0) }
        translation.onPage = { [weak self] in self?.pageFound() }
        translation.onWords = { [weak self] in self?.wordsChanged($0) }
        translation.onStatus = { [weak self] in self?.statusChanged() }
    }

    /// Everything stops, and every picture is gone.
    func close(isAnimated: Bool = true) {
        guard !isClosed else { return }
        isClosed = true
        for task in [folding, settling, peeking] { task?.cancel() }
        hideNote()
        translation.close()
        let seconds = isCalm || !isAnimated ? 0 : Self.fading, surface = surface
        card?.disappear(seconds: seconds)
        bar?.leave(seconds: seconds)
        (card, bar) = (nil, nil)
        (panel.onCommand, panel.onOption, panel.onMove, panel.onReturn) = (nil, nil, nil, nil)
        panel.disappear(seconds: seconds) { surface.release() }
        outlets.closed()
    }

    // MARK: Following the translation

    private func pageFound() {
        guard let page = translation.page else { return }
        surface.isReading = false
        surface.glow(page.blocks.filter { !$0.isKept && translation.words[$0.id] == nil })
        offerBlocks()
        refreshBar()
    }

    private func wordsChanged(_ ids: [Int]) {
        surface.show(ids.map { (id: $0, words: translation.restored.contains($0) ? nil : translation.words[$0]) })
        offerBlocks()
        if let card, ids.contains(card.id) {
            // What was typed is in the picture now.
            if card.isWriting { closeCard(keepsText: false) } else if let content = cardContent(of: card.id) { card.update(content) }
        }
        if wantsBoth, !translation.words.isEmpty {
            wantsBoth = false
            change(to: .both)
        }
        refreshBar()
    }

    private func statusChanged() {
        if !translation.status.isBusy {
            surface.isReading = false
            surface.endGlow()
        }
        if translation.status == .notice(.unwritten) { card?.isWriting = false }
        refreshBar()
    }

    // MARK: Original, translation, both

    /// What the user has chosen. The preferences only remember whether that was both.
    func show(_ new: TranslationMode) {
        wantsBoth = false
        preferences[Key.translateView] = new == .both ? .both : .translation
        change(to: new)
    }

    func change(to new: TranslationMode) {
        guard new != mode else { return }
        let old = mode
        mode = new
        surface.showsOriginal = new == .original || isOptionHeld
        if new == .both { unfold() } else if old == .both { fold() }
        refreshBar()
    }

    /// For as long as Option is held down.
    private func showOriginal(while isHeld: Bool) {
        guard isHeld != isOptionHeld else { return }
        isOptionHeld = isHeld
        surface.showsOriginal = mode == .original || isHeld
        peeking?.cancel()
        guard isHeld, !panel.isKeyWindow else { return }
        // Nobody tells a window without the keyboard that a key was let go.
        peeking = Task { [weak self] in
            while NSEvent.modifierFlags.contains(.option) {
                guard (try? await Task.sleep(for: .milliseconds(40))) != nil else { return }
            }
            self?.showOriginal(while: false)
        }
    }

    /// The original comes out from behind the translation, and both find their place next to each other.
    private func unfold() {
        closeCard()
        hideNote()
        folding?.cancel()
        let start = visibleFrames, layout = PairLayout(size: translation.content.size, from: place, on: environment.screen(place.center).free)
        pair = layout
        nameLanguages()
        arrange(
            in: layout.frame.insetBy(dx: -PairLayout.air, dy: -PairLayout.air).union(place), from: start, seconds: isCalm ? 0 : Self.motion)
        bar?.forgetHand()
    }

    /// Both go back to where the translation was alone, one behind the other.
    private func fold() {
        closeCard()
        hideNote()
        let start = visibleFrames, seconds = isCalm ? 0 : Self.motion
        pair = nil
        bar?.forgetHand()
        guard seconds > 0 else { return settle() }
        surface.fold(to: arrangement(hasShadows: true), from: (local(start.translation), local(start.original)), seconds: seconds)
        folding = Task { [weak self] in
            guard (try? await Task.sleep(for: .seconds(seconds))) != nil else { return }
            self?.settle()
        }
    }

    /// The window lies exactly on the picture again.
    private func settle() {
        surface.forgetOriginal()
        arrange(in: place, from: (place, place), seconds: 0)
    }

    // MARK: Places

    /// The window gets a new frame, and in it everything goes to its place from wherever it is at the moment. All of these are
    /// in desktop points.
    private func arrange(in frame: CGRect, from start: (translation: CGRect, original: CGRect), seconds: CFTimeInterval) {
        // Windows only begin at whole points. What is in them need not.
        let frame = frame.integral
        origin = frame.origin
        panel.arrange(Desktop.flipped(frame), hasShadow: pair == nil && !coversDisplay) {
            surface.arrange(
                arrangement(hasShadows: pair != nil), from: (local(start.translation), local(start.original)), seconds: seconds)
        }
    }

    private func arrangement(hasShadows: Bool) -> TranslationSurface.Arrangement {
        TranslationSurface.Arrangement(
            translation: local(pair?.translation ?? place), original: pair.map { local($0.original) }, cornerRadius: cornerRadius,
            hasShadows: hasShadows)
    }

    /// From desktop points to those of the window, and back.
    private func local(_ rect: CGRect) -> CGRect { rect.offsetBy(dx: -origin.x, dy: -origin.y) }
    func onDesktop(_ rect: CGRect) -> CGRect { rect.offsetBy(dx: origin.x, dy: origin.y) }

    /// Where both pictures are at this very moment, in desktop points.
    private var visibleFrames: (translation: CGRect, original: CGRect) {
        let frames = surface.visibleFrames
        return (onDesktop(frames.translation), onDesktop(frames.original))
    }

    /// As round as a window on the screen. A picture of a whole display has no corners as long as it lies on that.
    private var cornerRadius: CGFloat {
        guard !coversDisplay || pair != nil else { return 0 }
        let size = translation.content.size, look = OutputLook(cornerRadius: OutputLook.systemCornerRadius)
        let radius = translation.content.isShaped ? look.cornerRadius : look.cornerRadius(forContent: size)
        return CGFloat(radius) * (pair?.translation ?? place).width / max(size.width, 1)
    }

    /// The part of a display that panels may cover.
    func limits(at point: CGPoint) -> CGRect {
        let screen = environment.screen(point)
        return coversDisplay ? screen.usable : screen.free
    }

    /// The user has moved the window. The bar comes along, and finds a better place once the mouse is still.
    private func moved() {
        let new = Desktop.flipped(panel.frame).origin, shift = CGVector(dx: new.x - origin.x, dy: new.y - origin.y)
        origin = new
        place = place.offsetBy(dx: shift.dx, dy: shift.dy)
        pair = pair?.moved(by: shift)
        hideNote()
        settling?.cancel()
        settling = Task { [weak self] in
            repeat {
                guard (try? await Task.sleep(for: .milliseconds(120))) != nil else { return }
            } while NSEvent.pressedMouseButtons & 1 == 1
            guard let self else { return }
            bar?.forgetHand()
            placeBar(seconds: isCalm ? 0 : 0.18)
        }
    }

    // MARK: Bar

    private func refreshBar(isAnimated: Bool = true) {
        guard let bar else { return }
        let page = translation.page, moves = isAnimated && !isCalm
        bar.content.show(
            TranslationBar.State(
                mode: mode, status: translation.status, source: page?.source.map { TranslationLanguages.name(of: $0) },
                target: TranslationLanguages.name(of: translation.target), hasPicture: !translation.words.isEmpty,
                hasText: page?.blocks.isEmpty == false),
            isAnimated: moves)
        nameLanguages()
        placeBar(seconds: moves ? 0.16 : 0)
    }

    private func nameLanguages() {
        guard pair != nil else { return }
        surface.name(translation.page?.source.map { TranslationLanguages.name(of: $0) }, TranslationLanguages.name(of: translation.target))
    }

    private func placeBar(seconds: CFTimeInterval) {
        guard let bar else { return }
        let area = pair?.frame ?? place, limits = limits(at: area.center)
        let size = bar.content.fit(into: limits.width - 2 * Placement.margin)
        let corner = Placement.toolbar(size: size, extra: Self.captionRoom, around: area, in: limits)
        bar.place(CGRect(origin: corner, size: size), isCaptionBelow: corner.y >= area.maxY, seconds: seconds)
    }
}

extension CGRect {
    nonisolated var center: CGPoint { CGPoint(x: midX, y: midY) }
}
