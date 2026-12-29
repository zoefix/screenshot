import AppKit
import ScreenshotKit

/// The tools next to a finished selection: how it will look, and what to do with it.
final class SelectionBar: NSView {
    enum Action { case copy, save, cancel }

    var onAction: ((Action) -> Void)?
    var onStyle: ((OutputStyle) -> Void)?
    /// Name and key of the button under the pointer, or nil.
    var onDescribe: (((key: String, label: String)?) -> Void)?

    private let styles: [(OutputStyle, BarButton)]
    private let container = NSGlassEffectContainerView()

    init(style: OutputStyle) {
        let symbols: [(OutputStyle, String, String)] = [
            (.transparent, "app.shadow", L("style.transparent")), (.backdrop, "photo.artframe", L("style.backdrop")),
            (.plain, "square.dashed", L("style.plain")),
        ]
        styles = symbols.map { ($0.0, BarButton(symbol: $0.1, label: $0.2, target: nil, action: #selector(chooseStyle))) }
        super.init(frame: .zero)

        let save = BarButton(symbol: "square.and.arrow.down", label: L("action.save"), target: self, action: #selector(save))
        let cancel = BarButton(symbol: "xmark", label: L("action.cancel"), target: self, action: #selector(cancel))
        let copy = ProminentButton(symbol: "checkmark", title: L("action.copy"), target: self, action: #selector(copySelection))
        describe(save, key: "S", L("action.save"))
        describe(cancel, key: "esc", L("action.cancel"))
        copy.onFocusChange = { [weak self] in self?.onDescribe?($0 ? ("↩", L("action.copy")) : nil) }
        for (index, entry) in styles.enumerated() {
            entry.1.target = self
            describe(entry.1, key: String(index + 1), symbols[index].2)
        }

        let row = NSStackView(views: [group(styles.map(\.1)), group([cancel, save]), copy])
        row.spacing = 10
        container.spacing = 10
        container.contentView = row
        container.translatesAutoresizingMaskIntoConstraints = false
        addSubview(container)
        NSLayoutConstraint.activate([
            container.topAnchor.constraint(equalTo: topAnchor), container.bottomAnchor.constraint(equalTo: bottomAnchor),
            container.leadingAnchor.constraint(equalTo: leadingAnchor), container.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityRole(.toolbar)
        setAccessibilityLabel(L("selection.toolbar"))
        show(style)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func show(_ style: OutputStyle) {
        for (candidate, button) in styles { button.isChosen = candidate == style }
    }

    private func group(_ buttons: [BarButton]) -> NSView {
        let row = NSStackView(views: buttons)
        row.spacing = 2
        return GlassView(row, insets: NSEdgeInsets(top: 5, left: 5, bottom: 5, right: 5), cornerRadius: 22)
    }

    private func describe(_ button: BarButton, key: String, _ label: String) {
        button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? (key, label) : nil) }
    }

    @objc private func chooseStyle(_ sender: BarButton) {
        guard let style = styles.first(where: { $0.1 === sender })?.0 else { return }
        show(style)
        onStyle?(style)
    }

    @objc private func save() { onAction?(.save) }
    @objc private func cancel() { onAction?(.cancel) }
    @objc private func copySelection() { onAction?(.copy) }
}
