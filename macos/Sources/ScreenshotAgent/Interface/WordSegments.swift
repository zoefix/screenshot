import AppKit

/// A few words of which one is chosen. The light behind it glides to the next one.
final class WordSegments: NSStackView {
    var onChoose: ((Int) -> Void)?
    /// The word under the pointer, or nil.
    var onDescribe: ((Int?) -> Void)?
    private(set) var chosen = 0

    private let words: [String]
    private let light = CALayer()
    private var buttons: [WordButton] = []

    init(_ words: [String]) {
        self.words = words
        super.init(frame: .zero)
        spacing = 0
        wantsLayer = true
        light.backgroundColor = CGColor(gray: 1, alpha: 0.22)
        light.cornerRadius = BarButton.side / 2
        light.zPosition = -2
        layer?.addSublayer(light)
        buttons = words.indices.map { index in
            let button = WordButton { [weak self] in self?.onChoose?(index) }
            button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? index : nil) }
            button.setAccessibilityRole(.radioButton)
            return button
        }
        for button in buttons { addArrangedSubview(button) }
        setAccessibilityElement(true)
        setAccessibilityRole(.radioGroup)
        paint()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    func choose(_ index: Int, isAnimated: Bool) {
        guard index != chosen, buttons.indices.contains(index) else { return }
        chosen = index
        paint()
        moveLight(seconds: isAnimated ? 0.18 : 0)
    }

    override func layout() {
        super.layout()
        moveLight(seconds: 0)
    }

    private func paint() {
        for (index, button) in buttons.enumerated() {
            // Always as bold as the chosen one, so that nothing moves.
            button.show(WordButton.words(words[index], opacity: index == chosen ? 1 : 0.74))
            button.setAccessibilityValue(index == chosen ? 1 : 0)
        }
    }

    private func moveLight(seconds: CFTimeInterval) {
        guard buttons.indices.contains(chosen) else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(seconds == 0)
        CATransaction.setAnimationDuration(seconds)
        CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeInEaseOut))
        light.frame = buttons[chosen].frame
        CATransaction.commit()
    }
}
