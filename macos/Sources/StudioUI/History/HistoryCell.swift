import AppKit
import ScreenshotKit

/// A capture in the grid: its picture, and below it what it shows and when that was.
final class HistoryCell: NSView {
    /// Points that no picture is longer than in the grid, however wide the window is.
    static let longestSide: CGFloat = 220
    private static let padding: CGFloat = 10

    /// Selected, or about to be.
    var isChosen = false { didSet { if isChosen != oldValue { paint() } } }
    /// Whether the keyboard belongs to the grid.
    var isEmphasized = false { didSet { if isEmphasized != oldValue { paint() } } }
    /// What somebody who cannot see it can do with it.
    var onAction: ((HistoryAction) -> Void)?

    private let plate = CALayer()
    private let shade = CALayer()
    private let picture = CALayer()
    private let name = NSTextField(labelWithString: "")
    private let time = NSTextField(labelWithString: "")
    private let scrollBadge = NSImageView()
    private let marksBadge = NSImageView()
    private let placeholder = NSImageView()
    private var image: CGImage?
    /// Points for each of its pixels, at most. Small images stay small.
    private var largestFactor: CGFloat = 1
    /// The picture has corners and a shadow already.
    private var isFinished = false

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        layerContentsRedrawPolicy = .never
        plate.cornerRadius = 10
        shade.shadowColor = .black
        shade.shadowOpacity = 0.24
        shade.shadowRadius = 5
        shade.shadowOffset = CGSize(width: 0, height: 2)
        picture.masksToBounds = true
        picture.minificationFilter = .trilinear
        for sublayer in [plate, shade, picture] {
            sublayer.cornerCurve = .continuous
            layer?.addSublayer(sublayer)
        }
        buildCaption()
        setAccessibilityElement(true)
        setAccessibilityRole(.image)
        setAccessibilityHelp(L("access.history.help"))
        paint()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isFlipped: Bool { true }

    // MARK: Content

    func describe(_ entry: CaptureEntry, _ dates: HistoryDates) {
        let size = "\(entry.width) × \(entry.height)", moment = dates.moment(of: entry.date)
        let parts: [String?] = [
            entry.name, entry.appName == nil ? nil : entry.kindName, entry.hasMarks ? L("history.marked") : nil, moment,
            size,
        ]
        name.stringValue = entry.name
        time.stringValue = dates.time(of: entry.date)
        scrollBadge.isHidden = entry.kind != .long
        marksBadge.isHidden = !entry.hasMarks
        isFinished = entry.style == .transparent
        toolTip = "\(entry.name)\n\(moment) · \(size)"
        setAccessibilityLabel(parts.compactMap { $0 }.joined(separator: ", "))
        needsLayout = true
    }

    /// `factor` is how many points a pixel may take up at most.
    func show(_ new: CGImage?, factor: CGFloat = 1) {
        let appears = image == nil && new != nil && window != nil
        placeholder.isHidden = true
        image = new
        largestFactor = factor
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.contents = new
        arrange()
        CATransaction.commit()
        guard appears, !AccessOptions.current.isCalm else { return }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 0
        fade.duration = 0.14
        for sublayer in [shade, picture] { sublayer.add(fade, forKey: "appear") }
    }

    /// There is no picture to show, and none will come.
    func showNothing() { placeholder.isHidden = image != nil }

    /// The picture in this view, for whoever drags it somewhere else.
    var dragged: (image: CGImage, frame: CGRect)? { image.map { (image: $0, frame: pictureFrame) } }

    private func buildCaption() {
        name.font = .systemFont(ofSize: 12, weight: .medium)
        name.alignment = .center
        name.lineBreakMode = .byTruncatingTail
        name.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        time.font = .systemFont(ofSize: 11)
        time.textColor = .secondaryLabelColor
        for (badge, symbol) in [(scrollBadge, "scroll"), (marksBadge, "pencil.tip")] {
            badge.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
            badge.symbolConfiguration = NSImage.SymbolConfiguration(pointSize: 10, weight: .medium)
            badge.contentTintColor = .secondaryLabelColor
        }
        placeholder.image = NSImage(systemSymbolName: "photo", accessibilityDescription: nil)
        placeholder.symbolConfiguration = NSImage.SymbolConfiguration(pointSize: 26, weight: .regular)
        placeholder.contentTintColor = .tertiaryLabelColor
        placeholder.isHidden = true
        let details = NSStackView(views: [scrollBadge, marksBadge, time])
        details.spacing = 4
        for view in [placeholder, name, details] {
            view.translatesAutoresizingMaskIntoConstraints = false
            addSubview(view)
        }
        NSLayoutConstraint.activate([
            name.topAnchor.constraint(equalTo: bottomAnchor, constant: 5 - HistoryLayout.captionHeight),
            name.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            name.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            details.topAnchor.constraint(equalTo: name.bottomAnchor, constant: 1),
            details.centerXAnchor.constraint(equalTo: centerXAnchor),
            placeholder.centerXAnchor.constraint(equalTo: centerXAnchor),
            placeholder.centerYAnchor.constraint(equalTo: centerYAnchor, constant: -HistoryLayout.captionHeight / 2),
        ])
    }

    // MARK: Layout

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        arrange()
        CATransaction.commit()
    }

    private var plateFrame: CGRect {
        CGRect(x: 0, y: 0, width: bounds.width, height: max(0, bounds.height - HistoryLayout.captionHeight))
    }

    private var pictureFrame: CGRect {
        guard let image, bounds.height > 0 else { return .zero }
        let room = plateFrame.insetBy(dx: Self.padding, dy: Self.padding)
        let width = CGFloat(image.width), height = CGFloat(image.height)
        let factor = max(0, min(room.width / width, room.height / height, largestFactor))
        let size = CGSize(width: width * factor, height: height * factor)
        let frame = CGRect(
            x: room.midX - size.width / 2, y: room.midY - size.height / 2, width: size.width, height: size.height)
        return backingAlignedRect(frame, options: .alignAllEdgesNearest)
    }

    private func arrange() {
        let frame = pictureFrame, radius: CGFloat = isFinished ? 0 : min(6, min(frame.width, frame.height) * 0.13)
        plate.frame = plateFrame
        shade.frame = frame
        shade.isHidden = isFinished || image == nil
        shade.shadowPath = CGPath(
            roundedRect: CGRect(origin: .zero, size: frame.size), cornerWidth: radius, cornerHeight: radius,
            transform: nil)
        picture.frame = frame
        picture.cornerRadius = radius
        picture.borderWidth = isFinished ? 0 : 0.5
    }

    // MARK: Colors

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        paint()
    }

    private func paint() {
        let isContrasting = AccessOptions.current.isContrasting
        effectiveAppearance.performAsCurrentDrawingAppearance {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            let accent = NSColor.controlAccentColor, calm = NSColor.unemphasizedSelectedContentBackgroundColor
            plate.backgroundColor = isChosen ? (isEmphasized ? accent.withAlphaComponent(0.14) : calm).cgColor : nil
            plate.borderColor = (isEmphasized ? accent : NSColor.secondaryLabelColor).cgColor
            plate.borderWidth = !isChosen ? 0 : isContrasting ? 3 : isEmphasized ? 2 : 0
            picture.borderColor = (isContrasting ? NSColor.labelColor : NSColor.separatorColor).cgColor
            CATransaction.commit()
        }
    }

    // MARK: Pointer

    /// The words and symbols are part of the capture, not something of their own.
    override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }

    /// The grid knows what can be done, wherever in it somebody asks.
    override func menu(for event: NSEvent) -> NSMenu? { superview?.menu(for: event) }

    // MARK: Accessibility

    override func isAccessibilitySelected() -> Bool { isChosen }
    override func accessibilityChildren() -> [Any]? { [] }

    override func accessibilityPerformPress() -> Bool {
        onAction?(.preview)
        return onAction != nil
    }

    override func accessibilityCustomActions() -> [NSAccessibilityCustomAction]? {
        let actions: [HistoryAction] = [.edit, .copy, .read, .translate, .save, .reveal, .delete]
        return actions.map { action in
            NSAccessibilityCustomAction(name: action.title) { [weak self] in
                self?.onAction?(action)
                return self?.onAction != nil
            }
        }
    }
}
