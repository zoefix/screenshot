import AppKit
import ScreenshotCore
import ScreenshotKit

/// The marks as VoiceOver finds them: a list of what is only painted, above everything else and out of the way of the pointer.
final class MarkElements: NSView {
    /// Where a part of the document is in the view around this one, which is as large.
    var place: (CGRect) -> CGRect = { $0 }

    private let controller: MarkController
    /// Kept for as long as the mark is there, or VoiceOver would lose its place among them.
    private var elements: [UInt64: DrawnElement] = [:]
    private var known: [UInt64] = []

    init(_ controller: MarkController) {
        self.controller = controller
        super.init(frame: .zero)
        setAccessibilityRole(.group)
        setAccessibilityLabel(L("access.marks"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func isAccessibilityElement() -> Bool { !controller.document.isEmpty() }

    override func accessibilityChildren() -> [Any]? {
        let marks = controller.marks, selected = controller.document.selection()?.id
        elements = elements.filter { id, _ in marks.contains { $0.id == id } }
        return marks.map { mark in
            let element = elements[mark.id] ?? make(mark)
            elements[mark.id] = element
            element.setAccessibilityLabel(mark.name)
            element.setAccessibilitySelected(mark.id == selected)
            return element
        }
    }

    /// Listing them takes a while, so it is done only where somebody listens.
    func refresh() {
        guard AccessOptions.current.needsTime, !controller.isPressed else { return }
        let ids = controller.marks.map(\.id)
        guard ids != known else { return }
        known = ids
        NSAccessibility.post(element: self, notification: .layoutChanged)
    }

    private func make(_ mark: ListedMark) -> DrawnElement {
        let id = mark.id
        let element = DrawnElement(.layoutItem, place: { [weak self] in self?.frame(of: id) ?? .zero }) { [weak self] in
            self?.controller.select(id)
        }
        element.setAccessibilityParent(self)
        var actions = [action(L("history.delete")) { controller in
            controller.select(id)
            _ = controller.perform(.delete)
        }]
        if mark.tool == .text { actions.insert(action(L("access.mark.write")) { $0.open(id) }, at: 0) }
        element.setAccessibilityCustomActions(actions)
        return element
    }

    private func action(_ name: String, _ perform: @escaping (MarkController) -> Void) -> NSAccessibilityCustomAction {
        NSAccessibilityCustomAction(name: name) { [weak self] in
            guard let self else { return false }
            perform(controller)
            return true
        }
    }

    private func frame(of id: UInt64) -> CGRect {
        guard let mark = controller.marks.first(where: { $0.id == id }) else { return .zero }
        // A line has no height, and nothing to put a frame around.
        let area = place(mark.area)
        return placeOnScreen(area.insetBy(dx: min(0, (area.width - 12) / 2), dy: min(0, (area.height - 12) / 2)))
    }
}
