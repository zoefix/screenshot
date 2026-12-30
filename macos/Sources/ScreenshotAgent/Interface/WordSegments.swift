import AppKit
import ScreenshotKit

/// A few words of which one is chosen. The light behind it glides to the next one.
final class WordSegments: NSStackView {
    var onChoose: ((Int) -> Void)?
    /// The word that somebody is looking at, or nil.
    var onDescribe: ((Int?) -> Void)?
    private(set) var chosen = 0

    private let words: [String]
    private let light = CALayer()
    private var buttons: [WordButton] = []

    /// `keys` are those that choose the words, if there are any.
    init(_ words: [String], keys: [String] = []) {
        self.words = words
        super.init(frame: .zero)
        spacing = 0
        wantsLayer = true
        light.backgroundColor = CGColor(gray: 1, alpha: 0.17)
        light.borderColor = .white
        light.cornerRadius = BarButton.side / 2
        light.zPosition = -2
        layer?.addSublayer(light)
        buttons = words.indices.map { index in
            let button = WordButton(.choice) { [weak self] in self?.onChoose?(index) }
            button.onFocusChange = { [weak self] in self?.onDescribe?($0 ? index : nil) }
            button.name(words[index], key: keys.indices.contains(index) ? keys[index] : "")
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
        moveLight(seconds: isAnimated && !AccessOptions.current.isCalm ? 0.18 : 0)
    }

    override func layout() {
        super.layout()
        moveLight(seconds: 0)
    }

    private func paint() {
        for (index, button) in buttons.enumerated() {
            // Always as bold as the chosen one, so that nothing moves.
            button.show(WordButton.words(words[index], opacity: index == chosen ? 1 : 0.76))
            button.tell(isOn: index == chosen)
        }
    }

    private func moveLight(seconds: CFTimeInterval) {
        guard buttons.indices.contains(chosen) else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(seconds == 0)
        CATransaction.setAnimationDuration(seconds)
        CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeInEaseOut))
        light.frame = buttons[chosen].frame
        light.borderWidth = AccessOptions.current.isContrasting ? 1 : 0
        CATransaction.commit()
    }
}
