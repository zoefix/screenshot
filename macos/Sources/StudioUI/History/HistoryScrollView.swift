import AppKit

/// Lets the captures pass below the toolbar, but not begin there.
final class HistoryScrollView: NSScrollView {
    init() {
        super.init(frame: .zero)
        automaticallyAdjustsContentInsets = false
        hasVerticalScroller = true
        autohidesScrollers = true
        drawsBackground = false
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        guard let window else { return }
        let covered = max(0, convert(bounds, to: nil).maxY - window.contentLayoutRect.maxY)
        guard covered != contentInsets.top else { return }
        let isAtTop = contentView.bounds.minY <= -contentInsets.top
        contentInsets.top = covered
        if isAtTop { scrollToTop() }
    }

    func scrollToTop() {
        contentView.scroll(to: CGPoint(x: 0, y: -contentInsets.top))
        reflectScrolledClipView(contentView)
    }
}
