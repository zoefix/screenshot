import AppKit
import ScreenshotKit

/// Carries the bar next to the picture. It is wider than the bar, which can therefore grow and shrink with its words while
/// the window stays as it is. Clicks go through wherever there is nothing to see.
final class TranslationBarPanel: NSPanel {
    private static let size = CGSize(width: 1600, height: BarButton.barHeight + 24)
    /// Between the bar and its caption.
    private static let gap: CGFloat = 8

    let content: TranslationBar
    private let board = NSView()
    private let present: (NSPanel, _ parent: NSPanel?) -> Void
    /// Where the bar has to be, in desktop points.
    private var row = CGRect.null
    private var caption: GlassNote?
    private var isCaptionBelow = true
    /// The user has put it somewhere else, so it stays there.
    private var isPlacedByHand = false
    private var isArranging = false

    init(_ content: TranslationBar, level: NSWindow.Level, present: @escaping (NSPanel, _ parent: NSPanel?) -> Void) {
        self.content = content
        self.present = present
        super.init(
            contentRect: CGRect(origin: .zero, size: Self.size), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        behaveAsTranslation()
        self.level = level
        hasShadow = false
        isMovableByWindowBackground = true
        appearance = NSAppearance(named: .darkAqua)
        board.frame = CGRect(origin: .zero, size: Self.size)
        contentView = board
        content.translatesAutoresizingMaskIntoConstraints = false
        board.addSubview(content)
        NSLayoutConstraint.activate([
            content.centerXAnchor.constraint(equalTo: board.centerXAnchor), content.centerYAnchor.constraint(equalTo: board.centerYAnchor),
        ])
        content.onDescribe = { [weak self] in self?.describe($0) }
        delegate = self
        setAccessibilityLabel(L("translate.toolbar"))
    }

    /// The keyboard belongs to the picture, or to the card of a block.
    override var canBecomeKey: Bool { false }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    /// `row` is where the bar itself has to be, in desktop points.
    func place(_ row: CGRect, isCaptionBelow: Bool, seconds: CFTimeInterval) {
        guard row != self.row else { return }
        self.row = row
        let size = Self.size, middle = CGPoint(x: row.midX.rounded(), y: row.midY.rounded())
        let wanted = CGRect(x: middle.x - size.width / 2, y: middle.y - size.height / 2, width: size.width, height: size.height)
        let target = isPlacedByHand ? frame : Desktop.flipped(wanted)
        if !isPlacedByHand { self.isCaptionBelow = isCaptionBelow }
        if target != frame { describe(nil) }
        isArranging = true
        defer { isArranging = false }
        guard seconds > 0 else {
            setFrame(target, display: true)
            return board.layoutSubtreeIfNeeded()
        }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = seconds
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            context.allowsImplicitAnimation = true
            if target != frame { animator().setFrame(target, display: true) }
            board.layoutSubtreeIfNeeded()
        }
    }

    /// The pictures are somewhere else by now, so the place that the user has chosen means nothing any more.
    func forgetHand() {
        isPlacedByHand = false
        row = .null
    }

    /// Comes in from a little below.
    func appear(isCalm: Bool) {
        let target = frame
        isArranging = true
        defer { isArranging = false }
        alphaValue = 0
        if !isCalm { setFrameOrigin(CGPoint(x: target.minX, y: target.minY - 6)) }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = isCalm ? 0.12 : 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            animator().alphaValue = 1
            if !isCalm { animator().setFrame(target, display: true) }
        }
    }

    /// Goes together with everything around it.
    func leave(seconds: CFTimeInterval) {
        describe(nil)
        content.onDescribe = nil
        disappear(seconds: seconds)
    }

    // MARK: Caption

    /// Says what is under the pointer, and which key does the same.
    func describe(_ hints: TranslationBar.Hints?) {
        caption?.disappear(seconds: 0)
        caption = nil
        guard let hints, !hints.isEmpty else { return }
        let hasKeys = hints.contains { !$0.key.isEmpty }
        let words: NSView = hasKeys ? KeyHints(hints, isOnGlass: true)
            : GlassNote.words(hints.map(\.label).joined(separator: "\n"), size: 11.5, width: 420, lines: 4)
        let caption = GlassNote(words, level: level), size = caption.frame.size, place = Desktop.flipped(frame)
        let distance = BarButton.barHeight / 2 + Self.gap
        caption.place(at: CGPoint(
            x: place.midX - size.width / 2, y: isCaptionBelow ? place.midY + distance : place.midY - distance - size.height))
        self.caption = caption
        present(caption, self)
    }
}

extension TranslationBarPanel: NSWindowDelegate {
    func windowDidMove(_ notification: Notification) {
        // When it moves together with the picture, the pointer is over there.
        if !isArranging, NSEvent.pressedMouseButtons & 1 == 1, frame.contains(NSEvent.mouseLocation) { isPlacedByHand = true }
    }
}
