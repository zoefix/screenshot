import AppKit
import ScreenshotKit

/// Shows which keys are pressed, at the lower middle of what is recorded. A window of its own, so the system puts it into the
/// movie for nothing. Lets every click through.
final class KeyPanel {
    /// After the last key, in seconds.
    private static let rest = 1.4
    /// Modifiers that are held down on their own are shown only when it seems to be meant. Usually a key follows at once.
    private static let hold = 0.35
    private static let margin: CGFloat = 24

    private let panel: NSPanel
    private let view: KeyLineView
    private var line = KeyLine()
    private var expiry: Task<Void, Never>?

    /// `area` is in desktop points. The window is there all the time, so that nothing but its content has to be drawn when a key
    /// is pressed.
    init(in area: CGRect) {
        // In a small area the keys are smaller, too.
        view = KeyLineView(side: (area.height * 0.07).clamped(26, 46).rounded())
        let height = min(view.height + 2 * Self.margin, area.height)
        panel = NSPanel(
            contentRect: Desktop.flipped(CGRect(x: area.minX, y: area.maxY - height, width: area.width, height: height)),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = RecordLevel.companions
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .none
        let holder = NSView()
        view.translatesAutoresizingMaskIntoConstraints = false
        view.alphaValue = 0
        holder.addSubview(view)
        let room = view.widthAnchor.constraint(lessThanOrEqualTo: holder.widthAnchor, constant: -Self.margin)
        // What is typed gives way, but keys do not get any smaller.
        room.priority = .defaultHigh
        NSLayoutConstraint.activate([
            view.centerXAnchor.constraint(equalTo: holder.centerXAnchor), view.centerYAnchor.constraint(equalTo: holder.centerYAnchor), room,
        ])
        panel.contentView = holder
        // VoiceOver says what is typed by itself.
        panel.setAccessibilityElement(false)
        panel.orderFrontRegardless()
    }

    var windowID: CGWindowID { CGWindowID(panel.windowNumber) }

    func show(_ stroke: KeyStroke) {
        guard case .held(let keys) = stroke else {
            line.add(stroke)
            return show(line.parts, for: Self.rest)
        }
        // While there is something to read, it is not disturbed by what may come next.
        guard line.isEmpty else { return }
        expiry?.cancel()
        guard !keys.isEmpty else { return hide() }
        expiry = Task {
            try? await Task.sleep(for: .seconds(Self.hold))
            if !Task.isCancelled { show([.keys(keys, count: 1)], for: nil) }
        }
    }

    /// Nil shows it until something else happens.
    private func show(_ parts: [KeyLine.Part], for seconds: Double?) {
        view.show(parts)
        view.layer?.removeAllAnimations()
        view.alphaValue = 1
        expiry?.cancel()
        expiry = seconds.map { seconds in
            Task {
                try? await Task.sleep(for: .seconds(seconds))
                if !Task.isCancelled { hide() }
            }
        }
    }

    private func hide() {
        line.clear()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.2; view.animator().alphaValue = 0 }
    }

    func close() {
        expiry?.cancel()
        panel.orderOut(nil)
        panel.contentView = nil
        panel.close()
    }
}

/// White keys and what was typed on a piece of glass.
final class KeyLineView: NSView {
    /// Around the keys, and between them.
    private static let padding: CGFloat = 10, gap: CGFloat = 8

    private let side: CGFloat
    private let row = NSStackView()
    private var shown: [KeyLine.Part] = []

    /// `side` is that of a key.
    init(side: CGFloat) {
        self.side = side
        super.init(frame: .zero)
        row.spacing = Self.gap
        row.edgeInsets = NSEdgeInsets(top: Self.padding, left: Self.padding, bottom: Self.padding, right: Self.padding)
        row.heightAnchor.constraint(equalToConstant: height).isActive = true
        let glass = GlassView(row, insets: NSEdgeInsets(), cornerRadius: cornerRadius + Self.padding, isDark: true)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        wantsLayer = true
        setAccessibilityElement(false)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    var height: CGFloat { side + 2 * Self.padding }
    private var cornerRadius: CGFloat { (side * 0.23).rounded() }

    func show(_ parts: [KeyLine.Part]) {
        guard parts != shown else { return }
        shown = parts
        row.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for part in parts {
            switch part {
            case .text(let text): row.addArrangedSubview(typed(text))
            case .keys(let keys, let count):
                for key in keys { row.addArrangedSubview(cap(key)) }
                if count > 1 { row.addArrangedSubview(label("×\(count)", size: side * 0.34, opacity: 0.85)) }
            }
        }
        layoutSubtreeIfNeeded()
    }

    private func cap(_ key: String) -> NSView {
        let isWord = key.count > 1, name = label(key, size: side * (isWord ? 0.32 : 0.45)), cap = NSView()
        cap.wantsLayer = true
        cap.layer?.backgroundColor = NSColor.white.withAlphaComponent(0.16).cgColor
        cap.layer?.cornerRadius = cornerRadius
        cap.layer?.cornerCurve = .continuous
        // A thin light from above, as on a real key.
        cap.layer?.borderWidth = 0.5
        cap.layer?.borderColor = NSColor.white.withAlphaComponent(AccessOptions.current.isContrasting ? 0.9 : 0.22).cgColor
        name.translatesAutoresizingMaskIntoConstraints = false
        cap.addSubview(name)
        NSLayoutConstraint.activate([
            cap.heightAnchor.constraint(equalToConstant: side), cap.widthAnchor.constraint(greaterThanOrEqualToConstant: side),
            name.centerXAnchor.constraint(equalTo: cap.centerXAnchor), name.centerYAnchor.constraint(equalTo: cap.centerYAnchor),
            name.leadingAnchor.constraint(greaterThanOrEqualTo: cap.leadingAnchor, constant: side * 0.2),
        ])
        return cap
    }

    /// The end of a longer text is what has just been typed.
    private func typed(_ text: String) -> NSView {
        let line = label(text, size: side * 0.48), holder = NSStackView(views: [line])
        line.lineBreakMode = .byTruncatingHead
        // Gives way to the edge of the area, but not to the wish of the row to be as narrow as it can.
        line.setContentCompressionResistancePriority(NSLayoutConstraint.Priority(500), for: .horizontal)
        holder.edgeInsets = NSEdgeInsets(top: 0, left: side * 0.16, bottom: 0, right: side * 0.16)
        return holder
    }

    private func label(_ text: String, size: CGFloat, opacity: CGFloat = 1) -> NSTextField {
        let label = NSTextField.plain(size: size, weight: .semibold, color: .white.withAlphaComponent(opacity))
        label.stringValue = text
        label.setAccessibilityElement(false)
        return label
    }
}
