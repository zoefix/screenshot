import AppKit
import ScreenshotKit

/// Who translates, how that is going, and what the user can do when something is in the way.
final class StatusWords: NSStackView {
    var onAction: ((TranslationAction) -> Void)?
    /// The whole story while the pointer is here, or nil.
    var onDescribe: ((String?) -> Void)?
    /// Leaves out the words where there is little room. They are still there for the pointer and for VoiceOver.
    var isShort = false { didSet { label.isHidden = isShort } }

    private var status = TranslationStatus.reading
    private let spinner = NSProgressIndicator()
    private let icon = NSImageView()
    private let label = NSTextField.plain(size: 13, weight: .semibold, digits: true, color: .white)
    private var buttons: [WordButton] = []
    private var isHovered = false

    init() {
        super.init(frame: .zero)
        spacing = 7
        edgeInsets = NSEdgeInsets(top: 0, left: 9, bottom: 0, right: 9)
        spinner.style = .spinning
        spinner.controlSize = .small
        icon.symbolConfiguration = .init(pointSize: 13.5, weight: .semibold)
        icon.setContentHuggingPriority(.required, for: .horizontal)
        label.setContentCompressionResistancePriority(.required, for: .horizontal)
        for view in [spinner, icon, label] as [NSView] { addArrangedSubview(view) }
        heightAnchor.constraint(equalToConstant: BarButton.side).isActive = true
        wantsLayer = true
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
        refresh()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func show(_ new: TranslationStatus, isAnimated: Bool) {
        guard new != status else { return }
        let isCounting = if case .waiting = new, case .waiting = status { true } else { false }
        status = new
        if isAnimated, !isCounting { fadeOver() }
        refresh()
        if isHovered { onDescribe?(story) }
        if !isCounting { announce() }
    }

    private func refresh() {
        label.stringValue = status.text
        label.isHidden = isShort
        icon.image = status.symbol.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: nil) }
        icon.contentTintColor = color
        icon.isHidden = status.symbol == nil
        icon.setAccessibilityLabel(status.text)
        spinner.isHidden = !status.isBusy
        if status.isBusy { spinner.startAnimation(nil) } else { spinner.stopAnimation(nil) }
        buttons.forEach { $0.removeFromSuperview() }
        buttons = status.actions.map { action in
            let button = WordButton(height: 22, padding: 10, rest: 0.2) { [weak self] in self?.onAction?(action) }
            button.show(WordButton.words(action.name, size: 12))
            return button
        }
        for button in buttons { addArrangedSubview(button) }
    }

    private var color: NSColor {
        switch status {
        case .done(let service): service == nil ? .white : .systemGreen
        case .notice(let notice) where notice.isWarning: .systemYellow
        default: .white
        }
    }

    /// Everything that is not to be read already.
    private var story: String? {
        let parts = [isShort ? status.text : nil, status.detail].compactMap(\.self)
        return parts.isEmpty ? nil : parts.joined(separator: "\n")
    }

    private func fadeOver() {
        let change = CATransition()
        change.type = .fade
        change.duration = 0.16
        layer?.add(change, forKey: "change")
    }

    /// Only how it has ended. Everything else would interrupt what VoiceOver is reading.
    private func announce() {
        guard !status.isBusy, window?.isVisible == true else { return }
        let words = [status.text, status.detail].compactMap(\.self).joined(separator: " ")
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [.announcement: words])
    }

    override func mouseEntered(with event: NSEvent) {
        isHovered = true
        onDescribe?(story)
    }

    override func mouseExited(with event: NSEvent) {
        isHovered = false
        onDescribe?(nil)
    }
}
