import AppKit
import Canvas
import ScreenshotKit

/// A row below the toolbar with what can be chosen for the tool in use, and nothing else.
final class MarkOptionsBar: NSView {
    static let height: CGFloat = 32

    var onChoose: ((MarkOption, String) -> Void)?
    /// Find and cover what is sensitive.
    var onFind: (() -> Void)?
    /// The name of the choice under the pointer.
    var onDescribe: ((String?) -> Void)?

    private let row = NSStackView()
    private var shown: [String] = []
    private var choices: [(option: MarkOption, choice: String, button: BarButton)] = []
    /// All of them, from left to right.
    private(set) var buttons: [GlassButton] = []

    init() {
        super.init(frame: .zero)
        row.spacing = 2
        let glass = GlassView(row, insets: NSEdgeInsets(top: 4, left: 5, bottom: 4, right: 5), cornerRadius: Self.height / 2, isDark: true)
        glass.translatesAutoresizingMaskIntoConstraints = false
        addSubview(glass)
        NSLayoutConstraint.activate([
            glass.topAnchor.constraint(equalTo: topAnchor), glass.bottomAnchor.constraint(equalTo: bottomAnchor),
            glass.leadingAnchor.constraint(equalTo: leadingAnchor), glass.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityRole(.toolbar)
        setAccessibilityLabel(L("marks.options"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// Builds new buttons only when the tool offers something else than before.
    func show(_ controller: MarkController) {
        let options = controller.options, contents = options.flatMap { option in option.choices.map { option.id + "." + $0.id } }
        if contents != shown {
            shown = contents
            // A choice may lead to others. The keyboard stays where it was among them.
            let place = buttons.firstIndex { $0.hasKeyboard }
            build(options)
            if controller.styledTool == .redaction { addFinder() }
            if let place, !buttons.isEmpty { buttons[min(place, buttons.count - 1)].takeKeyboard() }
        }
        guard let style = controller.style else { return }
        for (option, choice, button) in choices { button.isChosen = option.chosen(in: style) == choice }
    }

    private func build(_ options: [MarkOption]) {
        row.arrangedSubviews.forEach { $0.removeFromSuperview() }
        choices = []
        buttons = []
        for (index, option) in options.enumerated() {
            if index > 0 { row.addArrangedSubview(Hairline()) }
            for choice in option.choices {
                let button = add(choice.picture.face, choice.name, .choice) { [weak self] in self?.onChoose?(option, choice.id) }
                choices.append((option, choice.id, button))
            }
        }
    }

    private func addFinder() {
        row.addArrangedSubview(Hairline())
        _ = add(.symbol("text.magnifyingglass"), L("secrets.find"), .action) { [weak self] in self?.onFind?() }
    }

    private func add(_ face: BarButton.Face, _ name: String, _ kind: GlassButton.Kind, _ perform: @escaping () -> Void) -> BarButton {
        let button = BarButton(face, label: name, kind: kind, side: 24, onPress: perform)
        button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? name : nil) }
        buttons.append(button)
        row.addArrangedSubview(button)
        return button
    }
}

extension MarkOption.Picture {
    var face: BarButton.Face {
        switch self {
        case .symbol(let name): .symbol(name)
        case .dot(let diameter): .dot(diameter)
        case .text(let text): .text(text)
        case .color(let hex): .color(NSColor(mark: hex))
        }
    }
}

extension NSColor {
    /// `hex` is 0xRRGGBB.
    convenience init(mark hex: UInt32) {
        self.init(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}

/// Separates groups inside of one piece of glass.
final class Hairline: NSView {
    init() {
        super.init(frame: .zero)
        wantsLayer = true
        let line = CALayer()
        line.backgroundColor = NSColor.white.withAlphaComponent(AccessOptions.current.isContrasting ? 0.8 : 0.2).cgColor
        line.cornerRadius = 0.5
        line.frame = CGRect(x: 4, y: 0, width: 1, height: 16)
        layer?.addSublayer(line)
        widthAnchor.constraint(equalToConstant: 9).isActive = true
        heightAnchor.constraint(equalToConstant: 16).isActive = true
        setAccessibilityElement(false)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }
}
