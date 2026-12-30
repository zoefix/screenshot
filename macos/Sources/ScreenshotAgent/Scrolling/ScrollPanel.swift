import AppKit
import ScreenshotKit

/// The controls of a long capture, next to the area: how it is going, a small picture of it, and the way out.
final class ScrollPanel: NSPanel {
    enum Action { case finish, cancel, turn }

    enum State {
        case ready, finishing
        case scrolling(StitchProgress)
    }

    var onAction: ((Action) -> Void)?

    /// For displays with two pixels per point.
    static let previewPixels = CGSize(width: 352, height: 640)
    private static let width: CGFloat = 212
    private static let previewLimit = CGSize(width: 176, height: 320)

    private let area: CGRect
    private let message = NSTextField.plain(size: 12.5, weight: .medium)
    private let length = NSTextField.plain(size: 11.5, digits: true, color: .secondaryLabelColor)
    private let preview = NSView()
    private let turnButton = NSButton()
    private let doneButton = NSButton()
    private let spinner = NSProgressIndicator()
    private lazy var previewWidth = preview.widthAnchor.constraint(equalToConstant: 0)
    private lazy var previewHeight = preview.heightAnchor.constraint(equalToConstant: 0)
    private var picture: Bitmap?

    /// `area` is in desktop points.
    init(beside area: CGRect) {
        self.area = area
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue + 1)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovableByWindowBackground = true
        build()
    }

    override var canBecomeKey: Bool { true }

    func appear() {
        resize()
        alphaValue = 0
        // Return and Escape work until the user clicks into the page.
        makeKeyAndOrderFront(nil)
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; animator().alphaValue = 1 }
    }

    func disappear() {
        guard contentView != nil else { return }
        spinner.stopAnimation(nil)
        orderOut(nil)
        preview.layer?.contents = nil
        picture = nil
        contentView = nil
        close()
    }

    func show(_ state: State, isHorizontal: Bool) {
        turnButton.image = NSImage(systemSymbolName: isHorizontal ? "arrow.right" : "arrow.down", accessibilityDescription: nil)
        turnButton.title = L(isHorizontal ? "scroll.sideways" : "scroll.down")
        switch state {
        case .ready:
            message.stringValue = L("scroll.begin")
            length.stringValue = ""
            previewHeight.constant = 0
            preview.layer?.contents = nil
        case .finishing:
            message.stringValue = L("scroll.finishing")
            doneButton.isEnabled = false
            turnButton.isEnabled = false
            spinner.isHidden = false
            spinner.startAnimation(nil)
        case .scrolling(let progress):
            switch progress.result {
            case .appended, .unchanged: message.stringValue = L("scroll.going")
            case .lost: message.stringValue = L("scroll.lost")
            case .full: message.stringValue = L("scroll.full")
            }
            message.textColor = progress.result == .lost || progress.result == .full ? .systemOrange : .labelColor
            length.stringValue = L("scroll.length", progress.length.formatted())
        }
        resize()
    }

    /// The whole capture so far, always complete, so that the end is in sight.
    func show(_ bitmap: Bitmap) {
        picture = bitmap
        let factor = min(Self.previewLimit.width / bitmap.size.width, Self.previewLimit.height / bitmap.size.height)
        previewWidth.constant = max(12, (bitmap.size.width * factor).rounded())
        previewHeight.constant = max(12, (bitmap.size.height * factor).rounded())
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        preview.layer?.contents = bitmap.surface
        CATransaction.commit()
        resize()
    }

    private func build() {
        message.maximumNumberOfLines = 3
        message.lineBreakMode = .byWordWrapping
        message.alignment = .center
        message.preferredMaxLayoutWidth = Self.width - 32
        length.alignment = .center
        preview.wantsLayer = true
        preview.layer?.cornerRadius = 6
        preview.layer?.cornerCurve = .continuous
        preview.layer?.masksToBounds = true
        preview.layer?.borderWidth = 0.5
        preview.layer?.borderColor = NSColor.white.withAlphaComponent(0.4).cgColor
        previewWidth.isActive = true
        previewHeight.isActive = true

        turnButton.bezelStyle = .accessoryBarAction
        turnButton.controlSize = .small
        turnButton.imagePosition = .imageLeading
        turnButton.target = self
        turnButton.action = #selector(turn)
        turnButton.toolTip = L("scroll.turn")
        spinner.style = .spinning
        spinner.controlSize = .small
        spinner.isHidden = true

        doneButton.title = L("action.done")
        doneButton.bezelStyle = .glass
        doneButton.tintProminence = .primary
        doneButton.keyEquivalent = "\r"
        let cancelButton = NSButton(title: L("action.cancel"), target: self, action: #selector(cancelCapture))
        cancelButton.bezelStyle = .glass
        cancelButton.keyEquivalent = "\u{1b}"
        doneButton.target = self
        doneButton.action = #selector(finish)
        for button in [doneButton, cancelButton] { button.controlSize = .large }

        let stack = NSStackView(views: [message, turnButton, preview, length, spinner, doneButton, cancelButton])
        stack.orientation = .vertical
        stack.alignment = .centerX
        stack.spacing = 10
        stack.widthAnchor.constraint(equalToConstant: Self.width - 32).isActive = true
        for button in [doneButton, cancelButton] { button.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        contentView = GlassView(stack, insets: NSEdgeInsets(top: 16, left: 16, bottom: 14, right: 16), cornerRadius: 22, isDark: true)
    }

    /// Right of the area, left of it, or inside of its right edge. Grows downwards while the picture gets longer.
    private func resize() {
        guard let contentView, let screen = Desktop.screen(at: CGPoint(x: area.midX, y: area.midY)) else { return }
        length.isHidden = length.stringValue.isEmpty
        preview.isHidden = previewHeight.constant == 0
        let size = contentView.fittingSize, place = Desktop.flipped(area), limits = screen.visibleFrame.insetBy(dx: 12, dy: 12)
        guard !isVisible else {
            let top = min(max(frame.maxY, limits.minY + size.height), limits.maxY)
            return setFrame(CGRect(x: frame.minX, y: top - size.height, width: size.width, height: size.height), display: true)
        }
        let x = place.maxX + 16 + size.width <= limits.maxX ? place.maxX + 16
            : place.minX - 16 - size.width >= limits.minX ? place.minX - 16 - size.width : limits.maxX - size.width
        let top = min(max(place.maxY, limits.minY + size.height + 360), limits.maxY)
        setFrame(CGRect(x: x.rounded(), y: top - size.height, width: size.width, height: size.height), display: true)
    }

    @objc private func finish() { onAction?(.finish) }
    @objc private func cancelCapture() { onAction?(.cancel) }
    @objc private func turn() { onAction?(.turn) }
}
