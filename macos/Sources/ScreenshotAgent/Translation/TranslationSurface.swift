import AppKit
import ScreenshotKit

/// Shows a picture with its translation, alone or next to the original, and finds out which block the pointer means.
final class TranslationSurface: NSView {
    /// Where the pictures are, in points of this view.
    struct Arrangement: Equatable {
        var translation: CGRect
        /// Nil as long as the original is not shown next to it.
        var original: CGRect?
        var cornerRadius: CGFloat
        /// The window has a shadow of its own as long as there is only one picture.
        var hasShadows = false
    }

    /// A block that can be pressed.
    struct Target {
        var id: Int
        /// Of the original and its translation, in pixels of the picture.
        var place: CGRect
        var words: String
        var original: String
    }

    /// The block under the pointer has changed.
    var onHover: ((Int?) -> Void)?
    /// A click, with the block under the pointer if there is one.
    var onClick: ((Int?) -> Void)?
    var onMenu: ((Int?) -> NSMenu)?
    /// The pointer has moved while Option was held, or was not.
    var onOption: ((Bool) -> Void)?
    /// The block that the keyboard has reached.
    var selected: Int?
    var canBeDragged = true

    private let picture: Bitmap
    private let pixels: CGSize
    private let isShaped: Bool
    private let translation: PictureCard
    private var original: PictureCard?
    private var titles: [CardTitle] = []
    private var arrangement = Arrangement(translation: .zero, cornerRadius: 0)
    /// What the pointer and VoiceOver can find, in the order people read it.
    private var targets: [Target] = []
    /// Made when somebody asks for them, which hardly anybody does.
    private var elements: [DrawnElement]?
    private var press: NSEvent?

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override var mouseDownCanMoveWindow: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    /// `pixels` are those of the original. The picture may have fewer when it is shown smaller anyway.
    init(_ picture: Bitmap, pixels: CGSize, isShaped: Bool) {
        self.picture = picture
        self.pixels = pixels
        self.isShaped = isShaped
        translation = PictureCard(picture, pixels: pixels, isShaped: isShaped)
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        layer?.addSublayer(translation.root)
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(L("translate.name"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private var isCalm: Bool { AccessOptions.current.isCalm }

    func release() {
        translation.release()
        original?.release()
        original = nil
        (targets, elements) = ([], nil)
        (onHover, onClick, onMenu, onOption) = (nil, nil, nil, nil)
    }

    // MARK: Pictures

    /// Where both pictures are at this very moment. Before the original comes out it is behind the translation.
    var visibleFrames: (translation: CGRect, original: CGRect) {
        let place = translation.visibleFrame
        return (place, original?.visibleFrame ?? place)
    }

    /// The pictures move from `start` to their places. Without seconds they are there at once.
    func arrange(_ new: Arrangement, from start: (translation: CGRect, original: CGRect), seconds: CFTimeInterval) {
        arrangement = new
        translation.move(from: start.translation, to: new.translation, cornerRadius: new.cornerRadius, hasShadow: new.hasShadows, seconds: seconds)
        if let place = new.original {
            let card = original ?? makeOriginal()
            card.move(
                from: start.original, to: place, cornerRadius: new.cornerRadius, hasShadow: new.hasShadows, fadesShadow: true, seconds: seconds)
        }
        placeTitles(seconds: seconds)
    }

    /// The original goes back behind the translation. `forgetOriginal` takes it away once it is there.
    func fold(to new: Arrangement, from start: (translation: CGRect, original: CGRect), seconds: CFTimeInterval) {
        arrangement = new
        translation.move(from: start.translation, to: new.translation, cornerRadius: new.cornerRadius, hasShadow: new.hasShadows, seconds: seconds)
        original?.move(
            from: start.original, to: new.translation, cornerRadius: new.cornerRadius, hasShadow: false, fadesShadow: true, seconds: seconds)
        for title in titles { title.fade(to: 0, seconds: seconds / 2) }
    }

    func forgetOriginal() {
        original?.release()
        original = nil
        titles.forEach { $0.removeFromSuperview() }
        titles = []
    }

    private func makeOriginal() -> PictureCard {
        let card = PictureCard(picture, pixels: pixels, isShaped: isShaped)
        layer?.insertSublayer(card.root, below: translation.root)
        original = card
        return card
    }

    // MARK: Titles

    private var languages: (source: String?, target: String?) = (nil, nil)

    /// The names of the languages above the pictures.
    func name(_ source: String?, _ target: String) {
        languages = (source, target)
        guard titles.count == 2 else { return }
        titles[0].show(L("translate.original"), language: source)
        titles[1].show(L("translate.translation"), language: target)
    }

    private func placeTitles(seconds: CFTimeInterval) {
        guard let place = arrangement.original else { return }
        if titles.isEmpty {
            titles = [CardTitle(), CardTitle()]
            for title in titles {
                title.alphaValue = 0
                addSubview(title)
            }
            name(languages.source, languages.target ?? "")
        }
        titles[0].place(above: place.origin, width: place.width)
        titles[1].place(above: arrangement.translation.origin, width: arrangement.translation.width)
        for title in titles { title.fade(to: 1, seconds: seconds) }
    }

    // MARK: Words

    var isReading = false {
        didSet { if isReading != oldValue { translation.setReading(isReading, isCalm: isCalm) } }
    }

    /// Whether the original shows in place of the translation.
    var showsOriginal: Bool {
        get { translation.showsOriginal }
        set { translation.showsOriginal = newValue }
    }

    /// The places of texts that are going to be translated.
    func glow(_ blocks: [PageBlock]) { translation.glow(blocks, isCalm: isCalm) }
    func endGlow() { translation.endGlow(isCalm: isCalm) }

    func show(_ changes: [(id: Int, words: PictureTranslation.Words?)]) { translation.show(changes, isCalm: isCalm) }

    // MARK: Blocks

    func offer(_ targets: [Target]) {
        self.targets = targets
        elements = nil
    }

    override func accessibilityChildren() -> [Any]? {
        let elements: [DrawnElement] = elements ?? targets.map { target -> DrawnElement in
            let id = target.id
            let element = DrawnElement(
                .button, place: { [weak self] in self?.screenArea(of: id) ?? .zero }, onPress: { [weak self] in self?.onClick?(id) })
            element.setAccessibilityLabel(target.words)
            element.setAccessibilityHelp(target.original)
            element.setAccessibilityParent(self)
            return element
        }
        self.elements = elements
        return (elements as [Any]) + (titles as [Any])
    }

    /// The same as in the menu, also what can be done about something that is in the way.
    override func accessibilityCustomActions() -> [NSAccessibilityCustomAction]? { onMenu?(selected).spokenActions }

    private func screenArea(of id: Int) -> CGRect? { area(of: id).map(placeOnScreen) }

    /// Outlines a block in every picture that is shown.
    func mark(_ id: Int?, _ marking: PictureCard.Marking) {
        let place = targets.first { $0.id == id }?.place
        translation.mark(place, marking)
        original?.mark(place, marking)
    }

    /// Where the translation of a block is in this view.
    func area(of id: Int) -> CGRect? { targets.first { $0.id == id }.map { translation.area(of: $0.place) } }

    /// The smallest one, as a text may lie within another one.
    func block(at point: CGPoint) -> Int? {
        guard let pixel = translation.pixel(at: point) ?? original?.pixel(at: point) else { return nil }
        let air = 4 * pixels.width / max(arrangement.translation.width, 1)
        let found = targets.filter { $0.place.insetBy(dx: -air, dy: -air).contains(pixel) }
        return found.min { $0.place.width * $0.place.height < $1.place.width * $1.place.height }?.id
    }

    // MARK: Pointer

    private func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    override func mouseMoved(with event: NSEvent) { track(event) }
    override func mouseEntered(with event: NSEvent) { track(event) }

    override func mouseExited(with event: NSEvent) {
        onHover?(nil)
        NSCursor.arrow.set()
    }

    private func track(_ event: NSEvent) {
        onOption?(event.modifierFlags.contains(.option))
        let id = block(at: point(event))
        onHover?(id)
        (id == nil ? NSCursor.arrow : .pointingHand).set()
    }

    override func mouseDown(with event: NSEvent) {
        press = event
        window?.makeFirstResponder(self)
    }

    override func mouseDragged(with event: NSEvent) {
        guard canBeDragged, let press else { return }
        let start = press.locationInWindow, now = event.locationInWindow
        guard hypot(now.x - start.x, now.y - start.y) >= 3 else { return }
        self.press = nil
        window?.performDrag(with: press)
    }

    override func mouseUp(with event: NSEvent) {
        guard press != nil else { return }
        press = nil
        onClick?(block(at: point(event)))
    }

    override func menu(for event: NSEvent) -> NSMenu? { onMenu?(block(at: point(event))) }

    /// The system has a key for the menu. It belongs to the block that the keyboard has reached.
    override func showContextMenuForSelection(_ sender: Any?) {
        let area = selected.flatMap { self.area(of: $0) } ?? arrangement.translation
        onMenu?(selected).popUp(positioning: nil, at: CGPoint(x: area.minX, y: area.maxY), in: self)
    }
}

private extension CardTitle {
    func fade(to opacity: CGFloat, seconds: CFTimeInterval) {
        guard seconds > 0 else {
            alphaValue = opacity
            return
        }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = seconds
            animator().alphaValue = opacity
        }
    }
}
